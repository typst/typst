//! Setting document metadata.
//!
//! PDF allows for the inclusion of metadata in a PDF document. To do so in krilla,
//! create a [`Metadata`] object, set the data, and then include it
//! in the document via [`Document::set_metadata`].
//!
//! [`Document::set_metadata`]: crate::document::Document::set_metadata
mod custom;
mod extension_schema;
mod predefined;
mod relax_ng;
pub mod xmp;

use pdf_writer::types::TrappingStatus;
use pdf_writer::{Finish, Name, Pdf, Ref, TextStr};
use std::borrow::Cow;
use std::cell::LazyCell;
use std::collections::BTreeMap;
use xmp_writer::{LangId, Timezone, XmpWriter};

use crate::configure::{Archival, Configuration, PdfVersion, ValidationError, Validators};
use crate::serialize::SerializeContext;

use self::custom::merge_schemas;
pub(crate) use self::extension_schema::write_extension_schemas;
use self::predefined::{is_predefined_pdfa_property, managed_schemas};
use self::xmp::{Namespace, Property, PropertyDescription, Schema, XmpError};

/// Metadata for a PDF document.
#[derive(Default, Clone, Debug)]
pub struct Metadata {
    pub(crate) title: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) creator: Option<String>,
    pub(crate) producer: Option<String>,
    pub(crate) keywords: Option<Vec<String>>,
    pub(crate) authors: Option<Vec<String>>,
    pub(crate) document_id: Option<String>,
    pub(crate) version_id: Option<String>,
    pub(crate) language: Option<String>,
    pub(crate) creation_date: Option<DateTime>,
    pub(crate) text_direction: Option<TextDirection>,
    pub(crate) page_layout: Option<PageLayout>,
    pub(crate) display_doc_title: bool,
    pub(crate) trapped: Option<bool>,
    pub(crate) custom_xmp_properties: Vec<Property>,
    pub(crate) custom_xmp_schemas: Vec<Schema>,
    pub(crate) custom_fields: BTreeMap<String, String>,
}

impl Metadata {
    /// Create new metadata.
    pub fn new() -> Self {
        Self {
            ..Default::default()
        }
    }

    /// The title of the document.
    pub fn title(mut self, title: String) -> Self {
        if !title.is_empty() {
            self.title = Some(title);
        }
        self
    }

    /// The description of the document.
    ///
    /// This should be a short, human-readable abstract, summary, or description
    /// of the topic of the document.
    pub fn description(mut self, description: String) -> Self {
        if !description.is_empty() {
            self.description = Some(description);
        }
        self
    }

    /// The keywords that describe the document.
    pub fn keywords(mut self, keywords: Vec<String>) -> Self {
        if !keywords.is_empty() {
            self.keywords = Some(keywords);
        }
        self
    }

    /// The main language of the document, as an RFC 3066 language tag.
    ///
    /// This property is required for some export modes, like for example PDF/A-3a.
    pub fn language(mut self, language: String) -> Self {
        if !language.is_empty() {
            self.language = Some(language);
        }
        self
    }

    /// The creator tool of the document.
    pub fn creator(mut self, creator: String) -> Self {
        if !creator.is_empty() {
            self.creator = Some(creator);
        }
        self
    }

    /// The producer tool of the document.
    pub fn producer(mut self, producer: String) -> Self {
        if !producer.is_empty() {
            self.producer = Some(producer);
        }
        self
    }

    /// The authors of the document.
    pub fn authors(mut self, authors: Vec<String>) -> Self {
        if !authors.is_empty() {
            self.authors = Some(authors);
        }
        self
    }

    /// The creation date of the document.
    pub fn creation_date(mut self, creation_date: DateTime) -> Self {
        self.creation_date = Some(creation_date);
        self
    }

    /// A document ID.
    ///
    /// This attribute will be used as an identifier for identifying
    /// different versions of the same document.
    pub fn document_id(mut self, document_id: String) -> Self {
        self.document_id = Some(document_id);
        self
    }

    /// A version ID.
    ///
    /// This attribute identifies a specific version of the document.
    pub fn version_id(mut self, version_id: String) -> Self {
        self.version_id = Some(version_id);
        self
    }

    /// The main text direction of the document.
    pub fn text_direction(mut self, text_direction: TextDirection) -> Self {
        self.text_direction = Some(text_direction);
        self
    }

    /// How the viewer should lay out the pages.
    pub fn page_layout(mut self, page_layout: PageLayout) -> Self {
        self.page_layout = Some(page_layout);
        self
    }

    /// Whether the viewer should show the title of the document in its title bar, rather
    /// than the file name.
    ///
    /// Validators that require it set it regardless.
    pub fn display_doc_title(mut self, display_doc_title: bool) -> Self {
        self.display_doc_title = display_doc_title;
        self
    }

    /// Whether the document has been trapped.
    ///
    /// If this is not set, the trapping status is unknown.
    pub fn trapped(mut self, trapped: bool) -> Self {
        self.trapped = Some(trapped);
        self
    }

    /// Add a custom XMP property.
    pub fn custom_xmp_property(mut self, property: Property) -> Self {
        self.custom_xmp_properties.push(property);
        self
    }

    /// Add a schema describing the properties of a custom XMP namespace.
    pub fn custom_xmp_schema(mut self, schema: Schema) -> Self {
        self.custom_xmp_schemas.push(schema);
        self
    }

    /// Add a custom field to the document information dictionary.
    ///
    /// If a field with the same name was already added, its value will be
    /// replaced. Returns `None` for empty names and names reserved for standard
    /// document information fields.
    ///
    /// **Note**: Custom fields are ignored when exporting to PDF/A-2, PDF/A-3 and
    /// PDF/A-4. PDF/A-2 and PDF/A-3 readers ignore the document information
    /// dictionary, and in PDF/A-4 it may only contain `ModDate`.
    #[must_use]
    pub fn custom_field(mut self, name: String, value: String) -> Option<Self> {
        if name.is_empty() || is_standard_document_info_field(&name) {
            return None;
        }

        self.custom_fields.insert(name, value);
        Some(self)
    }

    /// The value of the `Trapped` key, which defaults to `False` if a
    /// standard requires a known value. krilla never traps a document.
    fn trapped_or_default(&self, validators: Validators) -> Option<bool> {
        self.trapped
            .or_else(|| validators.requires_trapped().then_some(false))
    }

    pub(crate) fn has_document_info(&self) -> bool {
        self.title.is_some()
            || self.producer.is_some()
            || self.keywords.is_some()
            || self.authors.is_some()
            || self.creator.is_some()
            || self.creation_date.is_some()
            || self.description.is_some()
            || self.trapped.is_some()
            || !self.custom_fields.is_empty()
    }

    pub(crate) fn serialize_xmp_metadata<'n>(
        &'n self,
        xmp: &mut XmpWriter<'n>,
        sc: &mut SerializeContext,
        instance_id: &str,
    ) -> Result<(), XmpError> {
        if let Some(title) = &self.title {
            xmp.title([(None, title.as_str())]);
        }

        if let Some(description) = &self.description {
            xmp.description([(None, description.as_str())]);
        }

        if let Some(keywords) = &self.keywords {
            let joined = keywords.join(", ");
            xmp.pdf_keywords(joined.as_str());
        }

        match &self.authors {
            Some(authors) if sc.serialize_settings().pdf_version() >= PdfVersion::Pdf20 => {
                // PDF 2.0+ deprecates the document information dictionary, so
                // we can use the array here.
                xmp.creator(authors.iter().map(String::as_str));
            }
            Some(authors) => {
                // Turns out that if the authors are given in both the document
                // information dictionary and the XMP metadata, Acrobat takes a
                // little bit of both: The first author from the document
                // information dictionary and the remaining authors from the XMP
                // metadata.
                //
                // To fix this for Acrobat, we could omit the remaining authors
                // or all metadata from the document information catalog (it is
                // optional) and only write XMP. However, not all other tools
                // (including Apple Preview) read the XMP data. This means we do
                // want to include all authors in the document information
                // dictionary.
                //
                // Thus, the only alternative is to fold all authors into a
                // single `<rdf:li>` in the XMP metadata. This is, in fact,
                // exactly what the PDF/A spec Part 1 section 6.7.3 has to say
                // about the matter. It's a bit weird to not use the array (and
                // it makes Acrobat show the author list in quotes), but there's
                // not much we can do about that.
                let joined = authors.join(", ");
                xmp.creator([joined.as_str()]);
            }
            None => {}
        }

        if let Some(creator) = &self.creator {
            xmp.creator_tool(creator);
        }

        if let Some(producer) = &self.producer {
            xmp.producer(producer);
        }

        let validators = sc.serialize_settings().validators();
        if let Some(version_id) = &self.version_id {
            xmp.version_id(version_id);
        } else if validators.requires_version_metadata() {
            xmp.version_id("1");
        }

        if let Some(lang) = &self.language {
            xmp.language([LangId(lang)]);
        }

        if let Some(trapped) = self.trapped_or_default(validators) {
            xmp.trapped(trapped);
        }

        if let Some(date) = self.creation_date.map(xmp_date) {
            xmp.modify_date(date);
            xmp.create_date(date);

            if sc
                .serialize_settings()
                .validators()
                .requires_file_provenance_information()
            {
                let mut history = xmp.history();
                let mut saved = history.add_event();

                saved
                    .action(xmp_writer::ResourceEventAction::Saved)
                    .when(date);

                if !sc
                    .serialize_settings()
                    .validators()
                    .prohibits_instance_id_in_xmp_metadata()
                {
                    saved.instance_id(&format!("{instance_id}_source"));
                }

                saved.finish();

                let mut converted = history.add_event();

                converted
                    .action(xmp_writer::ResourceEventAction::Converted)
                    .when(date);

                if let Some(creator) = &self.creator {
                    converted.software_agent(creator);
                }

                if !sc
                    .serialize_settings()
                    .validators()
                    .prohibits_instance_id_in_xmp_metadata()
                {
                    converted.instance_id(&format!("{instance_id}_source"));
                }
            }
        } else {
            sc.register_validation_error(ValidationError::MissingDocumentDate);
        }

        self.serialize_custom_xmp(xmp, sc)
    }

    /// A RELAX NG schema describing the XMP metadata of the document.
    pub(crate) fn relax_ng_schema(&self) -> String {
        let schemas = merge_schemas(
            managed_schemas().iter().map(Cow::Borrowed),
            self.custom_xmp_schemas.iter().map(Cow::Borrowed),
        );
        let mut undescribed: Vec<(&Namespace, &str)> = vec![];
        for property in &self.custom_xmp_properties {
            let uri = property.namespace.uri();
            if !schemas
                .iter()
                .any(|s| s.namespace.uri() == uri && s.get(&property.name).is_some())
                && !undescribed
                    .iter()
                    .any(|(ns, name)| ns.uri() == uri && *name == property.name)
            {
                undescribed.push((&property.namespace, &property.name));
            }
        }

        relax_ng::relax_ng_schema(&schemas, &undescribed)
    }

    /// The attached schemas that need a PDF/A extension schema, without the
    /// descriptions of predefined properties.
    pub(crate) fn extension_schemas(&self, validators: Validators) -> Vec<Cow<'_, Schema>> {
        let xmp_2005 = validators.uses_xmp_2005_predefined_schemas();
        self.custom_xmp_schemas
            .iter()
            .filter_map(|schema| {
                let uri = schema.namespace.uri();
                let is_predefined = |desc: &PropertyDescription| {
                    is_predefined_pdfa_property(uri, &desc.name, xmp_2005)
                };
                if !schema.properties.iter().any(is_predefined) {
                    return Some(Cow::Borrowed(schema));
                }

                let mut schema = schema.clone();
                schema.properties.retain(|desc| !is_predefined(desc));
                (!schema.properties.is_empty()).then_some(Cow::Owned(schema))
            })
            .collect()
    }

    pub(crate) fn serialize_document_info(
        &self,
        ref_: &mut Ref,
        pdf: &mut Pdf,
        config: Configuration,
    ) {
        if config.validators().prohibits_info_dict() {
            return;
        }

        if self.has_document_info() {
            let ref_ = ref_.bump();
            let mut document_info = LazyCell::new(|| pdf.document_info(ref_));

            // ALl of those are deprecated in PDF 2.0 and will only be written
            // to the XMP metadata.
            if config.version() < PdfVersion::Pdf20 {
                if let Some(title) = &self.title {
                    document_info.title(TextStr(title));
                }

                if let Some(description) = &self.description {
                    document_info.subject(TextStr(description));
                }

                if let Some(keywords) = &self.keywords {
                    let joined = keywords.join(", ");
                    document_info.keywords(TextStr(&joined));
                }

                if let Some(authors) = &self.authors {
                    let joined = authors.join(", ");
                    document_info.author(TextStr(&joined));
                }

                if let Some(creator) = &self.creator {
                    document_info.creator(TextStr(creator));
                }

                if let Some(producer) = &self.producer {
                    document_info.producer(TextStr(producer));
                }

                if let Some(trapped) = self.trapped_or_default(config.validators()) {
                    document_info.trapped(if trapped {
                        TrappingStatus::Trapped
                    } else {
                        TrappingStatus::NotTrapped
                    });
                }
            }

            if let Some(date_time) = self.creation_date {
                document_info.modified_date(pdf_date(date_time));
                document_info.creation_date(pdf_date(date_time));
            }

            // See https://github.com/LaurenzV/krilla/pull/419#issuecomment-5142992957.
            if !matches!(
                config.validators().archival(),
                Some(
                    Archival::A2_A
                        | Archival::A2_B
                        | Archival::A2_U
                        | Archival::A3_A
                        | Archival::A3_B
                        | Archival::A3_U
                )
            ) {
                for (name, value) in &self.custom_fields {
                    document_info.pair(Name(name.as_bytes()), TextStr(value));
                }
            }
        }
    }
}

fn is_standard_document_info_field(name: &str) -> bool {
    matches!(
        name,
        "Title"
            | "Author"
            | "Subject"
            | "Keywords"
            | "Creator"
            | "Producer"
            | "CreationDate"
            | "ModDate"
            | "Trapped"
    )
}

/// A datetime. Invalid values will be clamped.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct DateTime {
    /// The year (0-9999).
    pub(crate) year: u16,
    /// The month (0-11).
    pub(crate) month: Option<u8>,
    /// The day (0-31).
    pub(crate) day: Option<u8>,
    /// The hour (0-23).
    pub(crate) hour: Option<u8>,
    /// The minute (0-59).
    pub(crate) minute: Option<u8>,
    /// The second (0-59).
    pub(crate) second: Option<u8>,
    /// The hour offset from UTC (-23 through 23).
    pub(crate) utc_offset_hour: Option<i8>,
    /// The minute offset from UTC (0-59). Will carry over the sign from
    /// `utc_offset_hour`.
    pub(crate) utc_offset_minute: u8,
}

impl DateTime {
    /// Create a new, minimal date. The year will be clamped within the range
    /// 0-9999.
    #[inline]
    pub fn new(year: u16) -> Self {
        Self {
            year: year.min(9999),
            month: None,
            day: None,
            hour: None,
            minute: None,
            second: None,
            utc_offset_hour: None,
            utc_offset_minute: 0,
        }
    }

    /// Add the month field. It will be clamped within the range 1-12.
    #[inline]
    pub fn month(mut self, month: u8) -> Self {
        self.month = Some(month.clamp(1, 12));
        self
    }

    /// Add the day field. It will be clamped within the range 1-31.
    #[inline]
    pub fn day(mut self, day: u8) -> Self {
        self.day = Some(day.clamp(1, 31));
        self
    }

    /// Add the hour field. It will be clamped within the range 0-23.
    #[inline]
    pub fn hour(mut self, hour: u8) -> Self {
        self.hour = Some(hour.min(23));
        self
    }

    /// Add the minute field. It will be clamped within the range 0-59.
    #[inline]
    pub fn minute(mut self, minute: u8) -> Self {
        self.minute = Some(minute.min(59));
        self
    }

    /// Add the second field. It will be clamped within the range 0-59.
    #[inline]
    pub fn second(mut self, second: u8) -> Self {
        self.second = Some(second.min(59));
        self
    }

    /// Add the offset from UTC in hours. If not specified, the time will be
    /// assumed to be local to the viewer's time zone. It will be clamped within
    /// the range -23-23.
    #[inline]
    pub fn utc_offset_hour(mut self, hour: i8) -> Self {
        self.utc_offset_hour = Some(hour.clamp(-23, 23));
        self
    }

    /// Add the offset from UTC in minutes. This will have the same sign as set in
    /// [`Self::utc_offset_hour`]. It will be clamped within the range 0-59.
    #[inline]
    pub fn utc_offset_minute(mut self, minute: u8) -> Self {
        self.utc_offset_minute = minute.min(59);
        self
    }
}

/// Converts a datetime to a pdf-writer date.
pub(crate) fn pdf_date(date_time: DateTime) -> pdf_writer::Date {
    // We always assume a full date with all fields because for some reason
    // Acrobat doesn't like PDF/A-1 files without everything set.
    pdf_writer::Date::new(date_time.year)
        .month(date_time.month.unwrap_or(1))
        .day(date_time.day.unwrap_or(1))
        .hour(date_time.hour.unwrap_or(0))
        .minute(date_time.minute.unwrap_or(0))
        .second(date_time.second.unwrap_or(0))
        .utc_offset_hour(date_time.utc_offset_hour.unwrap_or(0))
        .utc_offset_minute(date_time.utc_offset_minute)
}

/// Converts a datetime to an xmp-writer datetime.
fn xmp_date(datetime: DateTime) -> xmp_writer::DateTime {
    let timezone = match (datetime.utc_offset_hour, datetime.utc_offset_minute) {
        (Some(h), m) => Some(Timezone::Local {
            hour: h,
            minute: m as i8,
        }),
        _ => Some(Timezone::Utc),
    };

    // We always assume a full date with all fields because for some reason
    // Acrobat doesn't like PDF/A-1 files without everything set.
    xmp_writer::DateTime {
        year: datetime.year,
        month: Some(datetime.month.unwrap_or(1)),
        day: Some(datetime.day.unwrap_or(1)),
        hour: Some(datetime.hour.unwrap_or(0)),
        minute: Some(datetime.minute.unwrap_or(0)),
        second: Some(datetime.second.unwrap_or(0)),
        timezone,
    }
}

/// The main text direction of the document.
#[allow(missing_docs)]
#[derive(Copy, Clone, Debug)]
pub enum TextDirection {
    LeftToRight,
    RightToLeft,
}

impl TextDirection {
    pub(crate) fn to_pdf(self) -> pdf_writer::types::Direction {
        match self {
            TextDirection::LeftToRight => pdf_writer::types::Direction::L2R,
            TextDirection::RightToLeft => pdf_writer::types::Direction::R2L,
        }
    }
}

/// How the viewer should lay out the pages.
#[derive(Copy, Clone, Debug)]
pub enum PageLayout {
    /// Only a single page at a time.
    SinglePage,
    /// A single, continuously scrolling column of pages.
    OneColumn,
    /// Two continuously scrolling columns of pages, laid out with odd-numbered
    /// pages on the left.
    TwoColumnLeft,
    /// Two continuously scrolling columns of pages, laid out with odd-numbered
    /// pages on the right (like in a left-bound book).
    TwoColumnRight,
    /// Only two pages are visible at a time, laid out with odd-numbered pages
    /// on the left. PDF 1.5+.
    TwoPageLeft,
    /// Only two pages are visible at a time, laid out with odd-numbered pages
    /// on the right (like in a left-bound book). PDF 1.5+.
    TwoPageRight,
}

impl PageLayout {
    pub(crate) fn to_pdf(self) -> pdf_writer::types::PageLayout {
        match self {
            PageLayout::SinglePage => pdf_writer::types::PageLayout::SinglePage,
            PageLayout::OneColumn => pdf_writer::types::PageLayout::OneColumn,
            PageLayout::TwoColumnLeft => pdf_writer::types::PageLayout::TwoColumnLeft,
            PageLayout::TwoColumnRight => pdf_writer::types::PageLayout::TwoColumnRight,
            PageLayout::TwoPageLeft => pdf_writer::types::PageLayout::TwoPageLeft,
            PageLayout::TwoPageRight => pdf_writer::types::PageLayout::TwoPageRight,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::xmp::{Namespace, PropertyDescription, Schema, SimpleType, Value};
    use super::Metadata;

    #[test]
    fn relax_ng_prefixes_dont_collide_with_custom_prefixes() {
        let rng = Metadata::new()
            .custom_xmp_property(
                Namespace::new("ui", "http://example.com/ui#").property("label", "Label"),
            )
            .custom_xmp_property(
                Namespace::new("rng", "http://example.com/rng#").property("grammar", "Grammar"),
            )
            .relax_ng_schema();

        assert!(rng.contains(r#"<grammar xmlns="http://relaxng.org/ns/structure/1.0""#));
        assert!(rng.contains(r#"xmlns:ui="http://example.com/ui#""#));
        assert!(rng.contains(r#"xmlns:rng="http://example.com/rng#""#));
        assert!(rng.contains(r#"xmlns:ui1="http://ns.iso.org/iso-16684-2/xmp-schema-ui-info/1.0""#));
        assert!(rng.contains("<ui1:label"));
        assert!(!rng.contains("xmpmeta"));
    }

    #[test]
    fn relax_ng_describes_trapped() {
        let rng = Metadata::new()
            .trapped(true)
            .custom_xmp_property(
                Namespace::new("ex", "http://example.com/ex#").property("kind", "private"),
            )
            .relax_ng_schema();

        assert!(rng.contains(r#"<element name="pdf:Trapped">"#));
    }

    #[test]
    fn relax_ng_expects_uris_as_resources() {
        let ns = Namespace::new("ex", "http://example.com/ex#");
        let rng = Metadata::new()
            .custom_xmp_schema(Schema::new(ns.clone()).property(PropertyDescription::new(
                "policy",
                SimpleType::Uri,
                "Policy",
            )))
            .custom_xmp_property(ns.property("policy", Value::uri("https://example.com/")))
            .relax_ng_schema();

        assert!(rng.contains(
            r#"<define name="ISO16684-1.Types.Base.URI" combine="choice"><attribute name="rdf:resource"><text/></attribute></define>"#
        ));
    }

    #[test]
    fn custom_field_returns_none_for_ignored_names() {
        assert!(Metadata::new()
            .custom_field(String::new(), "value".to_string())
            .is_none());
        assert!(Metadata::new()
            .custom_field("Title".to_string(), "value".to_string())
            .is_none());

        let metadata = Metadata::new()
            .custom_field("CustomField".to_string(), "value".to_string())
            .unwrap();
        assert_eq!(
            metadata
                .custom_fields
                .get("CustomField")
                .map(String::as_str),
            Some("value")
        );
    }
}
