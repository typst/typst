//! PDF forms, allowing you to add interactive widgets to the document,
//! such as text fields, checkboxes, radio buttons, and more.
//!
//! There is only a single form in the entire document, but it can have
//! multiple fields. These fields are organized in a tree structure.
//! Each field can be displayed on the page via one or more annotations.

use pdf_writer::{types::FieldFlags, writers::Form, Finish, Ref, TextStr};

use crate::{
    annotation::{
        DualStateAppearanceStream, NamedAppearanceStream, SimpleAppearanceStream, WidgetAnnotation,
    },
    chunk_container::ChunkContainer,
    configure::{PdfVersion, ValidationError},
    form::{
        kind::{Checkbox, ChoiceOption, Radio},
        variable_text::{TextAlignment, VariableAppearance, VariableAppearanceData, VariableText},
    },
    geom::Rect,
    resource::ResourceDictionaryBuilder,
    serialize::SerializeContext,
    stream::Stream,
    surface::Location,
    tagging::AnnotationIdentifier,
};

pub(crate) struct AcroForm {
    pub(crate) field_tree: Option<FieldTree>,
    rd_builder: ResourceDictionaryBuilder,
}

impl AcroForm {
    pub(crate) fn prepare_for_serialization(
        &mut self,
        sc: &mut SerializeContext,
        chunk_container: &mut ChunkContainer,
    ) {
        self.field_tree.visit(&mut VisitContext {
            sc,
            chunk_container,
            rd_builder: &mut self.rd_builder,
        });
    }

    pub(crate) fn serialize(
        self,
        sc: &mut SerializeContext,
        chunk_container: &mut ChunkContainer,
        root_ref: Ref,
    ) {
        let mut chunk = sc.new_chunk();
        let mut form = chunk.indirect(root_ref).start::<Form>();

        if let Some(field_tree) = &self.field_tree {
            let fields = field_tree
                .fields
                .iter()
                .map(|node| node.serialize_node(sc, chunk_container, None));

            form.fields(fields);
        }

        self.rd_builder.finish().to_pdf_resources(
            &mut form,
            sc,
            &mut chunk_container.non_stream.resource_dictionaries,
        );

        form.finish();

        chunk_container.non_stream.forms = Some((root_ref, chunk));
    }
}

impl Default for AcroForm {
    fn default() -> Self {
        Self {
            field_tree: Default::default(),
            rd_builder: ResourceDictionaryBuilder::new_with_prefix("f").with_optional(true),
        }
    }
}

/// A field tree.
#[derive(Default)]
pub struct FieldTree {
    /// The children of the field tree.
    pub fields: Vec<Node>,
}

impl FieldTree {
    /// Create a new field tree.
    pub fn new() -> Self {
        Default::default()
    }

    /// Append a new child to the field tree.
    pub fn push(&mut self, node: impl Into<Node>) {
        self.fields.push(node.into());
    }
}

/// A field group.
pub struct FieldGroup {
    /// The name of the field group.
    /// The group name must not contain any period character (`.`).
    pub name: String,
    /// The children of the field group.
    pub fields: Vec<Node>,
}

impl FieldGroup {
    /// Create a new field group with the given name.
    pub fn new(name: String) -> Self {
        Self {
            name,
            fields: vec![],
        }
    }

    /// Append a new child to the field group.
    pub fn push(&mut self, node: impl Into<Node>) {
        self.fields.push(node.into());
    }

    fn serialize_group(
        &self,
        sc: &mut SerializeContext,
        chunk_container: &mut ChunkContainer,
        parent_ref: Option<Ref>,
    ) -> Ref {
        debug_assert!(
            !self.name.contains('.'),
            "field group name cannot contain a period"
        );

        let ref_ = sc.new_ref();
        let children: Vec<_> = self
            .fields
            .iter()
            .map(|node| node.serialize_node(sc, chunk_container, Some(ref_)))
            .collect();

        let mut field = chunk_container.non_stream.fields.form_field(ref_);
        field.partial_name(TextStr(&self.name)).children(children);

        if let Some(parent_ref) = parent_ref {
            field.parent(parent_ref);
        }

        ref_
    }
}

/// A node in a field tree.
// Allow unbalanced enum under the assumption there are way more Leafs than Groups
// under normal use.
#[allow(clippy::large_enum_variant)]
pub enum Node {
    /// A group node.
    Group(FieldGroup),
    /// A leaf node.
    Leaf(FieldKind),
}

impl Node {
    fn serialize_node(
        &self,
        sc: &mut SerializeContext,
        chunk_container: &mut ChunkContainer,
        parent_ref: Option<Ref>,
    ) -> Ref {
        match self {
            Self::Group(field_group) => {
                field_group.serialize_group(sc, chunk_container, parent_ref)
            }
            Self::Leaf(field_kind) => field_kind.serialize_field(sc, chunk_container, parent_ref),
        }
    }
}

impl<T> From<FormField<T>> for Node
where
    FormField<T>: Into<FieldKind>,
{
    fn from(value: FormField<T>) -> Self {
        Self::Leaf(value.into())
    }
}

impl From<FieldGroup> for Node {
    fn from(value: FieldGroup) -> Self {
        Self::Group(value)
    }
}

/// A type-agnostic field.
#[derive(Debug)]
pub enum FieldKind {
    /// A push button field.
    PushButton(FormField<kind::PushButton>),
    /// A checkbox field.
    Checkbox(FormField<kind::Checkbox>),
    /// A radio group field.
    Radio(FormField<kind::Radio>),
    /// A text field.
    Text(FormField<kind::Text>),
    /// A list box field.
    ListBox(FormField<kind::ListBox>),
    /// A combo box (dropdown) field.
    ComboBox(FormField<kind::ComboBox>),
    /// A signature field.
    Signature(FormField<kind::Signature>),
}

impl FieldKind {
    fn serialize_field(
        &self,
        sc: &mut SerializeContext,
        chunk_container: &mut ChunkContainer,
        parent_ref: Option<Ref>,
    ) -> Ref {
        match self {
            Self::PushButton(f) => f.serialize_field(sc, chunk_container, parent_ref),
            Self::Checkbox(f) => f.serialize_field(sc, chunk_container, parent_ref),
            Self::Radio(f) => f.serialize_field(sc, chunk_container, parent_ref),
            Self::Text(f) => f.serialize_field(sc, chunk_container, parent_ref),
            Self::ListBox(f) => f.serialize_field(sc, chunk_container, parent_ref),
            Self::ComboBox(f) => f.serialize_field(sc, chunk_container, parent_ref),
            Self::Signature(f) => f.serialize_field(sc, chunk_container, parent_ref),
        }
    }
}

impl From<FormField<kind::PushButton>> for FieldKind {
    fn from(value: FormField<kind::PushButton>) -> Self {
        Self::PushButton(value)
    }
}

impl From<FormField<kind::Checkbox>> for FieldKind {
    fn from(value: FormField<kind::Checkbox>) -> Self {
        Self::Checkbox(value)
    }
}

impl From<FormField<kind::Radio>> for FieldKind {
    fn from(value: FormField<kind::Radio>) -> Self {
        Self::Radio(value)
    }
}

impl From<FormField<kind::Text>> for FieldKind {
    fn from(value: FormField<kind::Text>) -> Self {
        Self::Text(value)
    }
}

impl From<FormField<kind::ComboBox>> for FieldKind {
    fn from(value: FormField<kind::ComboBox>) -> Self {
        Self::ComboBox(value)
    }
}

impl From<FormField<kind::ListBox>> for FieldKind {
    fn from(value: FormField<kind::ListBox>) -> Self {
        Self::ListBox(value)
    }
}

impl From<FormField<kind::Signature>> for FieldKind {
    fn from(value: FormField<kind::Signature>) -> Self {
        Self::Signature(value)
    }
}

/// A form field.
///
/// Fields can be created via [`FormField::push_button`],
/// [`FormField::checkbox`], [`FormField::radio`], [`FormField::text`],
/// [`FormField::listbox`], and [`FormField::combobox`].
#[derive(Debug, Default)]
pub struct FormField<T> {
    name: String,
    alt_name: Option<String>,
    mapping_name: Option<String>,
    flags: FieldFlags,
    pub(crate) identifier: Option<Ref>,
    pub(crate) annotations: Vec<AnnotationIdentifier>,
    kind: T,
    location: Option<Location>,
}

impl<T> FormField<T> {
    /// Set the alternative name of the field.
    /// This is used to refer to this field in the user interface,
    /// as well as for accessibility purposes.
    ///
    /// Note that the alt name might be required in some cases, for example
    /// when exporting to PDF/UA.
    pub fn set_alt_name(&mut self, alt_name: Option<String>) {
        self.alt_name = alt_name;
    }

    /// Set the alternative name of the field.
    /// This is used to refer to this field in the user interface,
    /// as well as for accessibility purposes.
    ///
    /// Note that the alt name might be required in some cases, for example
    /// when exporting to PDF/UA.
    pub fn with_alt_name(mut self, alt_name: Option<String>) -> Self {
        self.set_alt_name(alt_name);
        self
    }

    /// Set the mapping name of the field.
    /// This is used during submission/export.
    pub fn set_mapping_name(&mut self, mapping_name: Option<String>) {
        self.mapping_name = mapping_name;
    }

    /// Set the mapping name of the field.
    /// This is used during submission/export.
    pub fn with_mapping_name(mut self, mapping_name: Option<String>) -> Self {
        self.set_mapping_name(mapping_name);
        self
    }

    /// Set whether the field is read-only. Default: `false`.
    pub fn set_read_only(&mut self, read_only: bool) {
        self.flags.set(FieldFlags::READ_ONLY, read_only);
    }

    /// Set whether the field is read-only. Default: `false`.
    pub fn with_read_only(mut self, read_only: bool) -> Self {
        self.set_read_only(read_only);
        self
    }

    /// Set whether the field is required. Default: `false`.
    pub fn set_required(&mut self, required: bool) {
        self.flags.set(FieldFlags::REQUIRED, required);
    }

    /// Set whether the field is required. Default: `false`.
    pub fn with_required(mut self, required: bool) -> Self {
        self.set_required(required);
        self
    }

    /// Set whether the field will be exported during submission. Default: `true`.
    pub fn set_export(&mut self, export: bool) {
        self.flags.set(FieldFlags::NO_EXPORT, !export);
    }

    /// Set whether the field will be exported during submission. Default: `true`.
    pub fn with_export(mut self, export: bool) -> Self {
        self.set_export(export);
        self
    }

    /// Set the location of the field.
    pub fn set_location(&mut self, location: Option<Location>) {
        self.location = location;
    }

    /// Set the location of the field.
    pub fn with_location(mut self, location: Option<Location>) -> Self {
        self.set_location(location);
        self
    }
}

impl FormField<kind::PushButton> {
    /// Create a push button field.
    /// The field name must not contain any period character (`.`).
    pub fn push_button(name: String) -> Self {
        debug_assert!(!name.contains('.'), "field name cannot contain a period");
        Self {
            name,
            flags: FieldFlags::PUSHBUTTON,
            ..Default::default()
        }
    }

    /// Create a widget annotation for the push button field.
    ///
    /// - `rect`: The bounding box of the widget annotation that it should cover on the page.
    /// - `appearance`: The appearance of the widget annotation.
    pub fn new_widget(
        &self,
        rect: Rect,
        appearance: Stream,
    ) -> WidgetAnnotation<NamedAppearanceStream> {
        WidgetAnnotation::named(rect, "Yes".to_string(), appearance)
    }
}

impl FormField<kind::Checkbox> {
    /// Create a checkbox field.
    /// The field name must not contain any period character (`.`).
    pub fn checkbox(name: String, checked: bool) -> Self {
        debug_assert!(!name.contains('.'), "field name cannot contain a period");
        Self {
            name,
            kind: Checkbox {
                checked,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    /// Set whether the checkbox is checked by default.
    pub fn set_default_checked(&mut self, checked: Option<bool>) {
        self.kind.default_checked = checked;
    }

    /// Set whether the checkbox is checked by default.
    pub fn with_default_checked(mut self, checked: Option<bool>) -> Self {
        self.set_default_checked(checked);
        self
    }

    /// Create a widget annotation for the checkbox field.
    ///
    /// - `rect`: The bounding box of the widget annotation that it should cover on the page.
    /// - `off_appearance`: The appearance of the widget annotation when the checkbox is unchecked.
    /// - `on_appearance`: The appearance of the widget annotation when the checkbox is checked.
    pub fn new_widget(
        &self,
        rect: Rect,
        off_appearance: Stream,
        on_appearance: Stream,
    ) -> WidgetAnnotation<DualStateAppearanceStream> {
        WidgetAnnotation::dual(
            rect,
            self.kind.checked,
            "Off".to_string(),
            off_appearance,
            "Yes".to_string(),
            on_appearance,
        )
    }
}

impl FormField<kind::Radio> {
    /// Create a radio group field.
    /// The field name must not contain any period character (`.`).
    /// If the provided value is [`None`], no option is selected.
    pub fn radio(name: String, value: Option<String>) -> Self {
        debug_assert!(!name.contains('.'), "field name cannot contain a period");
        Self {
            name,
            flags: FieldFlags::RADIO,
            kind: Radio {
                value,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    /// Set the default value of the radio group.
    /// It should correspond to a value of one of the annotations.
    /// If the provided value is [`None`], no option is selected.
    pub fn set_default_value(&mut self, value: Option<String>) {
        self.kind.default_value = value;
    }

    /// Set the default value of the radio group.
    /// It should correspond to a value of one of the annotations.
    /// If the provided value is [`None`], no option is selected.
    pub fn with_default_value(mut self, value: Option<String>) -> Self {
        self.set_default_value(value);
        self
    }

    /// Set whether to allow unselecting all buttons of the radio group.
    /// Default: true
    pub fn set_allow_toggling_off(&mut self, allow_off: bool) {
        self.flags.set(FieldFlags::NO_TOGGLE_TO_OFF, !allow_off);
    }

    /// Set whether to allow unselecting all buttons of the radio group.
    /// Default: true
    pub fn with_allow_toggling_off(mut self, allow_off: bool) -> Self {
        self.set_allow_toggling_off(allow_off);
        self
    }

    /// Set whether to toggle on all buttons with the same value simultaneously.
    /// Default: false
    pub fn set_radios_in_unison(&mut self, in_unison: bool) {
        self.flags.set(FieldFlags::RADIOS_IN_UNISON, in_unison);
    }

    /// Set whether to toggle on all buttons with the same value simultaneously.
    /// Default: false
    pub fn with_radios_in_unison(mut self, in_unison: bool) -> Self {
        self.set_radios_in_unison(in_unison);
        self
    }

    /// Create a widget annotation for the radio group field, which is automatically marked as
    /// selected if the value matches the field's value.
    /// If [radios in unison](Self::set_radios_in_unison) is `false` (default) and two or more
    /// annotations share the same `value`, [`Self::new_widget_with_selected`] must be used instead.
    ///
    /// - `rect`: The bounding box of the widget annotation that it should cover on the page.
    /// - `value`: The value the widget annotation represents in the radio group. Cannot be 'Off'.
    /// - `off_appearance`: The appearance of the widget annotation when the radio button is off.
    /// - `on_appearance`: The appearance of the widget annotation when the radio button is on.
    pub fn new_widget(
        &self,
        rect: Rect,
        value: String,
        off_appearance: Stream,
        on_appearance: Stream,
    ) -> WidgetAnnotation<DualStateAppearanceStream> {
        self.new_widget_with_selected(
            rect,
            self.kind.value.as_ref() == Some(&value),
            value,
            off_appearance,
            on_appearance,
        )
    }

    /// Create a widget annotation for the radio group field, manually specifying whether the radio
    /// button is selected.
    /// This must be used if [radios in unison](Self::set_radios_in_unison) is `false` (default)
    /// and two or more annotations share the same `value`.
    ///
    /// - `rect`: The bounding box of the widget annotation that it should cover on the page.
    /// - `selected`: Whether this widget annotation (radio button) is selected.
    /// - `value`: The value the widget annotation represents in the radio group. Cannot be 'Off'.
    /// - `off_appearance`: The appearance of the widget annotation when the radio button is off.
    /// - `on_appearance`: The appearance of the widget annotation when the radio button is on.
    pub fn new_widget_with_selected(
        &self,
        rect: Rect,
        selected: bool,
        value: String,
        off_appearance: Stream,
        on_appearance: Stream,
    ) -> WidgetAnnotation<DualStateAppearanceStream> {
        debug_assert_ne!(
            value, "Off",
            "A radio button cannot have reserved value 'Off'"
        );
        WidgetAnnotation::dual(
            rect,
            selected,
            "Off".to_string(),
            off_appearance,
            value,
            on_appearance,
        )
    }
}

impl FormField<kind::Text> {
    /// Create a text field.
    /// The field name must not contain any period character (`.`).
    pub fn text(name: String) -> Self {
        Self {
            name,
            ..Default::default()
        }
    }

    /// Set whether the field should accept text across multiple lines.
    /// Default: false
    pub fn set_mutliline(&mut self, multiline: bool) {
        self.flags.set(FieldFlags::MULTILINE, multiline);
    }

    /// Set whether the field should accept text across multiple lines.
    /// Default: false
    pub fn with_mutliline(mut self, multiline: bool) -> Self {
        self.set_mutliline(multiline);
        self
    }

    /// Set whether the field should be treated as secret input (e.g., a password).
    /// Default: false
    pub fn set_password(&mut self, password: bool) {
        self.flags.set(FieldFlags::PASSWORD, password);
    }

    /// Set whether the field should be treated as secret input (e.g., a password).
    /// Default: false
    pub fn with_password(mut self, password: bool) -> Self {
        self.set_password(password);
        self
    }

    /// Set whether to divide the field in equally spaced positions (i.e., combs).
    /// If this is true, [max length](Self::set_max_length) should be set.
    /// Default: false
    pub fn set_comb(&mut self, comb: bool) {
        self.flags.set(FieldFlags::COMB, comb);
    }

    /// Set whether to divide the field in equally spaced positions (i.e., combs).
    /// If this is true, [max length](Self::set_max_length) should be set.
    /// Default: false
    pub fn with_comb(mut self, comb: bool) -> Self {
        self.set_comb(comb);
        self
    }

    /// Set the maximum length of the field's value, in number of characters.
    /// If the provided length is [`None`], the field accepts any number of characters.
    pub fn set_max_length(&mut self, max_len: Option<i32>) {
        self.kind.max_length = max_len;
    }

    /// Set the maximum length of the field's value, in number of characters.
    /// If the provided length is [`None`], the field accepts any number of characters.
    pub fn with_max_length(mut self, max_len: Option<i32>) -> Self {
        self.set_max_length(max_len);
        self
    }

    /// Set the value of the text field.
    /// Keep in mind the caller has the responsibility of creating and
    /// applying the corresponding appearance stream.
    pub fn set_value(&mut self, value: Option<String>) {
        self.kind.value = value;
    }

    /// Set the value of the text field.
    /// Keep in mind the caller has the responsibility of creating and
    /// applying the corresponding appearance stream.
    pub fn with_value(mut self, value: Option<String>) -> Self {
        self.set_value(value);
        self
    }

    /// Set the default value of the text field.
    pub fn set_default_value(&mut self, value: Option<String>) {
        self.kind.default_value = value;
    }

    /// Set the default value of the text field.
    pub fn with_default_value(mut self, value: Option<String>) -> Self {
        self.set_default_value(value);
        self
    }

    /// Set whether to enable spell checking on this field.
    /// Default: true
    pub fn set_spellcheck(&mut self, spellcheck: bool) {
        self.flags.set(FieldFlags::DO_NOT_SPELL_CHECK, !spellcheck);
    }

    /// Set whether to enable spell checking on this field.
    /// Default: true
    pub fn with_spellcheck(mut self, spellcheck: bool) -> Self {
        self.set_spellcheck(spellcheck);
        self
    }

    /// Set the appearance characteristics the value of the field should have when drawn.
    /// This is not used by krilla, but by future PDF readers when changing the value of the field.
    pub fn set_appearance(&mut self, appearance: VariableAppearance) {
        self.kind.variable_text.appearance = VariableAppearanceData::Value(appearance);
    }

    /// Set the appearance characteristics the value of the field should have when drawn.
    /// This is not used by krilla, but by future PDF readers when changing the value of the field.
    pub fn with_appearance(mut self, appearance: VariableAppearance) -> Self {
        self.set_appearance(appearance);
        self
    }

    /// Set the text alignment of the value of the field.
    /// This is not used by krilla, but by future PDF readers when changing the value of the field.
    pub fn set_text_alignment(&mut self, alignment: TextAlignment) {
        self.kind.variable_text.text_alignment = alignment;
    }

    /// Set the text alignment of the value of the field.
    /// This is not used by krilla, but by future PDF readers when changing the value of the field.
    pub fn with_text_alignment(mut self, alignment: TextAlignment) -> Self {
        self.set_text_alignment(alignment);
        self
    }

    /// Create a widget annotation for the text field.
    ///
    /// - `rect`: The bounding box of the widget annotation that it should cover on the page.
    /// - `appearance`: The appearance of the widget annotation, which should match the current
    ///   value of this field. It must contain [variable text marked content](crate::surface::Surface::start_variable_text).
    pub fn new_widget(
        &self,
        rect: Rect,
        appearance: Stream,
    ) -> WidgetAnnotation<SimpleAppearanceStream> {
        WidgetAnnotation::simple(rect, appearance)
    }
}

impl FormField<kind::ListBox> {
    /// Create a listbox field.
    /// The field name must not contain any period character (`.`).
    pub fn listbox(name: String) -> Self {
        Self {
            name,
            ..Default::default()
        }
    }

    /// Set the options available on the listbox.
    pub fn set_options(&mut self, options: Vec<ChoiceOption>) {
        self.kind.options = options;
    }

    /// Set the options available on the listbox.
    pub fn with_options(mut self, options: Vec<ChoiceOption>) -> Self {
        self.set_options(options);
        self
    }

    /// Set whether to accept selecting more than one option at a time.
    /// Default: false
    pub fn set_multiple_options(&mut self, multiple_options: bool) {
        self.flags.set(FieldFlags::MULTI_SELECT, multiple_options);
    }

    /// Set whether to accept selecting more than one option at a time.
    /// Default: false
    pub fn with_multiple_options(mut self, multiple_options: bool) -> Self {
        self.set_multiple_options(multiple_options);
        self
    }

    /// Set the value (index of selected [options](`Self::set_options`))
    /// of the listbox field.
    /// Keep in mind the caller has the responsibility of creating and
    /// applying the corresponding appearance stream.
    pub fn set_value(&mut self, mut value: Vec<usize>) {
        value.sort_unstable(); // indexes must be sorted in the `/I` entry
        self.kind.value = value;
    }

    /// Set the value (index of selected [options](`Self::set_options`))
    /// of the listbox field.
    /// Keep in mind the caller has the responsibility of creating and
    /// applying the corresponding appearance stream.
    pub fn with_value(mut self, value: Vec<usize>) -> Self {
        self.set_value(value);
        self
    }

    /// Set the default value (index of selected [options](`Self::set_options`))
    /// of the listbox field.
    /// Keep in mind the caller has the responsibility of creating and
    /// applying the corresponding appearance stream.
    pub fn set_default_value(&mut self, value: Vec<usize>) {
        self.kind.default_value = value;
    }

    /// Set the default value (index of selected [options](`Self::set_options`))
    /// of the listbox field.
    /// Keep in mind the caller has the responsibility of creating and
    /// applying the corresponding appearance stream.
    pub fn with_default_value(mut self, value: Vec<usize>) -> Self {
        self.set_default_value(value);
        self
    }

    /// Set the appearance characteristics the value of the field should have when drawn.
    /// This is not used by krilla, but by future PDF readers when changing the value of the field.
    pub fn set_appearance(&mut self, appearance: VariableAppearance) {
        self.kind.variable_text.appearance = VariableAppearanceData::Value(appearance);
    }

    /// Set the appearance characteristics the value of the field should have when drawn.
    /// This is not used by krilla, but by future PDF readers when changing the value of the field.
    pub fn with_appearance(mut self, appearance: VariableAppearance) -> Self {
        self.set_appearance(appearance);
        self
    }

    /// Set the text alignment of the value of the field.
    /// This is not used by krilla, but by future PDF readers when changing the value of the field.
    pub fn set_text_alignment(&mut self, alignment: TextAlignment) {
        self.kind.variable_text.text_alignment = alignment;
    }

    /// Set the text alignment of the value of the field.
    /// This is not used by krilla, but by future PDF readers when changing the value of the field.
    pub fn with_text_alignment(mut self, alignment: TextAlignment) -> Self {
        self.set_text_alignment(alignment);
        self
    }

    /// Create a widget annotation for the listbox field.
    ///
    /// - `rect`: The bounding box of the widget annotation that it should cover on the page.
    /// - `appearance`: The appearance of the widget annotation, which should match the current
    ///   value of this field. It must contain [variable text marked content](crate::surface::Surface::start_variable_text).
    pub fn new_widget(
        &self,
        rect: Rect,
        appearance: Stream,
    ) -> WidgetAnnotation<SimpleAppearanceStream> {
        WidgetAnnotation::simple(rect, appearance)
    }
}

impl FormField<kind::ComboBox> {
    /// Create a combobox field.
    /// The field name must not contain any period character (`.`).
    pub fn combobox(name: String) -> Self {
        Self {
            name,
            flags: FieldFlags::COMBO,
            ..Default::default()
        }
    }

    /// Set the options available on the combobox.
    pub fn set_options(&mut self, options: Vec<ChoiceOption>) {
        self.kind.options = options;
    }

    /// Set the options available on the combobox.
    pub fn with_options(mut self, options: Vec<ChoiceOption>) -> Self {
        self.set_options(options);
        self
    }

    /// Set whether to allow a free-form text option in addition to the given available options.
    /// Default: false
    pub fn set_edit(&mut self, edit: bool) {
        self.flags.set(FieldFlags::EDIT, edit);
    }

    /// Set whether to allow a free-form text option in addition to the given available options.
    /// Default: false
    pub fn with_edit(mut self, edit: bool) -> Self {
        self.set_edit(edit);
        self
    }

    /// Set whether to enable spell checking on this field.
    /// Only has effect if [the edit flag](Self::set_edit) is true.
    /// Default: true
    pub fn set_spellcheck(&mut self, spellcheck: bool) {
        self.flags.set(FieldFlags::DO_NOT_SPELL_CHECK, !spellcheck);
    }

    /// Set whether to enable spell checking on this field.
    /// Only has effect if [the edit flag](Self::set_edit) is true.
    /// Default: true
    pub fn with_spellcheck(mut self, spellcheck: bool) -> Self {
        self.set_spellcheck(spellcheck);
        self
    }

    /// Set the value (index of selected [option](`Self::set_options`))
    /// of the combobox field.
    /// Keep in mind the caller has the responsibility of creating and
    /// applying the corresponding appearance stream.
    pub fn set_value(&mut self, value: Option<usize>) {
        self.kind.value = value;
    }

    /// Set the value (index of selected [option](`Self::set_options`))
    /// of the combobox field.
    /// Keep in mind the caller has the responsibility of creating and
    /// applying the corresponding appearance stream.
    pub fn with_value(mut self, value: Option<usize>) -> Self {
        self.set_value(value);
        self
    }

    /// Set the default value (index of selected [option](`Self::set_options`))
    /// of the combobox field.
    /// Keep in mind the caller has the responsibility of creating and
    /// applying the corresponding appearance stream.
    pub fn set_default_value(&mut self, value: Option<usize>) {
        self.kind.default_value = value;
    }

    /// Set the default value (index of selected [option](`Self::set_options`))
    /// of the combobox field.
    /// Keep in mind the caller has the responsibility of creating and
    /// applying the corresponding appearance stream.
    pub fn with_default_value(mut self, value: Option<usize>) -> Self {
        self.set_default_value(value);
        self
    }

    /// Set the appearance characteristics the value of the field should have when drawn.
    /// This is not used by krilla, but by future PDF readers when changing the value of the field.
    pub fn set_appearance(&mut self, appearance: VariableAppearance) {
        self.kind.variable_text.appearance = VariableAppearanceData::Value(appearance);
    }

    /// Set the appearance characteristics the value of the field should have when drawn.
    /// This is not used by krilla, but by future PDF readers when changing the value of the field.
    pub fn with_appearance(mut self, appearance: VariableAppearance) -> Self {
        self.set_appearance(appearance);
        self
    }

    /// Set the text alignment of the value of the field.
    /// This is not used by krilla, but by future PDF readers when changing the value of the field.
    pub fn set_text_alignment(&mut self, alignment: TextAlignment) {
        self.kind.variable_text.text_alignment = alignment;
    }

    /// Set the text alignment of the value of the field.
    /// This is not used by krilla, but by future PDF readers when changing the value of the field.
    pub fn with_text_alignment(mut self, alignment: TextAlignment) -> Self {
        self.set_text_alignment(alignment);
        self
    }

    /// Create a widget annotation for the combobox field.
    ///
    /// - `rect`: The bounding box of the widget annotation that it should cover on the page.
    /// - `appearance`: The appearance of the widget annotation, which should match the current
    ///   value of this field. It must contain [variable text marked content](crate::surface::Surface::start_variable_text).
    pub fn new_widget(
        &self,
        rect: Rect,
        appearance: Stream,
    ) -> WidgetAnnotation<SimpleAppearanceStream> {
        WidgetAnnotation::simple(rect, appearance)
    }
}

impl FormField<kind::Signature> {
    /// Create a signature field.
    /// The field name must not contain any period character (`.`).
    pub fn signature(name: String) -> Self {
        Self {
            name,
            ..Default::default()
        }
    }

    /// Set which fields to lock when the document is signed via this signature field.
    /// Default: all fields.
    pub fn set_lock_field_filter(&mut self, field_filter: kind::SignatureLockFieldFilter) {
        self.kind.field_filter = field_filter;
    }

    /// Set which fields to lock when the document is signed via this signature field.
    /// Default: all fields.
    pub fn with_lock_field_filter(mut self, field_filter: kind::SignatureLockFieldFilter) -> Self {
        self.set_lock_field_filter(field_filter);
        self
    }

    /// Create a widget annotation for the signature field.
    ///
    /// - `rect`: The bounding box of the widget annotation that it should cover on the page.
    /// - `appearance`: The appearance of the widget annotation.
    pub fn new_widget(
        &self,
        rect: Rect,
        appearance: Stream,
    ) -> WidgetAnnotation<SimpleAppearanceStream> {
        WidgetAnnotation::simple(rect, appearance)
    }
}

#[allow(private_bounds)]
impl<T: SerializableField> FormField<T> {
    fn serialize_field(
        &self,
        sc: &mut SerializeContext,
        chunk_container: &mut ChunkContainer,
        parent_ref: Option<Ref>,
    ) -> Ref {
        let root_ref = self.identifier.unwrap_or_else(|| sc.new_ref());
        let pre_serialize_data = self.kind.pre_serialize(sc, chunk_container);
        let mut field = chunk_container.non_stream.fields.form_field(root_ref);

        let mut flags = self.flags;
        if sc.serialize_settings().pdf_version() < PdfVersion::Pdf15 {
            // TODO: throw error instead; cannot use a ValidationError::RequiresNewerPdfVersion
            // since that requires exporting to PDF/A or PDF/UA
            flags.remove(FieldFlags::RADIOS_IN_UNISON);
        }

        field.partial_name(TextStr(&self.name)).field_flags(flags);

        if let Some(parent_ref) = parent_ref {
            field.parent(parent_ref);
        }

        if let Some(alt_name) = &self.alt_name {
            field.alternate_name(TextStr(alt_name));
        }
        if self.alt_name.as_ref().is_none_or(String::is_empty) {
            sc.register_validation_error(ValidationError::MissingFieldAltName(self.location));
        }

        if let Some(mapping_name) = &self.mapping_name {
            field.mapping_name(TextStr(mapping_name));
        }

        self.kind.serialize_field(&mut field, pre_serialize_data);

        if !self.annotations.is_empty() {
            let annotations = self.annotations.iter().map(|identifier| {
                let page_annotations = sc.page_infos()[identifier.page_index].annotations();
                page_annotations[identifier.annot_index].0
            });
            field.children(annotations);
        }

        root_ref
    }
}

pub(crate) trait SerializableField {
    type PreSerializeData: Default;

    fn pre_serialize(
        &self,
        _sc: &mut SerializeContext,
        _chunk_container: &mut ChunkContainer,
    ) -> Self::PreSerializeData {
        Default::default()
    }

    fn serialize_field<'a>(
        &self,
        field: &mut pdf_writer::writers::Field<'a>,
        pre_serialize_data: Self::PreSerializeData,
    );
}

/// Field kind structs.
pub mod kind {
    use pdf_writer::Ref;
    use pdf_writer::{types::CheckBoxState, Finish, Name, TextStr};

    use crate::chunk_container::ChunkContainer;
    use crate::configure::PdfVersion;
    use crate::serialize::SerializeContext;

    use super::variable_text::VariableText;
    use super::SerializableField;

    /// A push button.
    /// Create a field of this type via [`FormField::push_button`](super::FormField::push_button).
    #[derive(Debug, Clone, Default)]
    pub struct PushButton;

    impl SerializableField for PushButton {
        type PreSerializeData = ();

        fn serialize_field<'a>(
            &self,
            field: &mut pdf_writer::writers::Field<'a>,
            _: Self::PreSerializeData,
        ) {
            field.field_type(pdf_writer::types::FieldType::Button);
        }
    }

    /// A checkbox.
    /// Create a field of this type via [`FormField::checkbox`](super::FormField::checkbox).
    #[derive(Debug, Clone, Default)]
    pub struct Checkbox {
        pub(super) checked: bool,
        pub(super) default_checked: Option<bool>,
    }

    impl SerializableField for Checkbox {
        type PreSerializeData = ();

        fn serialize_field<'a>(
            &self,
            field: &mut pdf_writer::writers::Field<'a>,
            _: Self::PreSerializeData,
        ) {
            let value = if self.checked {
                CheckBoxState::Yes
            } else {
                CheckBoxState::Off
            };
            let default_value = if self.default_checked.unwrap_or(false) {
                CheckBoxState::Yes
            } else {
                CheckBoxState::Off
            };

            field
                .field_type(pdf_writer::types::FieldType::Button)
                .checkbox_value(value)
                .checkbox_default_value(default_value);
        }
    }

    /// A radio group.
    /// Create a field of this type via [`FormField::radio`](super::FormField::radio).
    #[derive(Debug, Clone, Default)]
    pub struct Radio {
        pub(super) value: Option<String>,
        pub(super) default_value: Option<String>,
    }

    impl SerializableField for Radio {
        type PreSerializeData = ();

        fn serialize_field<'a>(
            &self,
            field: &mut pdf_writer::writers::Field<'a>,
            _: Self::PreSerializeData,
        ) {
            let value = if let Some(value) = &self.value {
                value.as_bytes()
            } else {
                b"Off"
            };
            let default_value = if let Some(value) = &self.default_value {
                value.as_bytes()
            } else {
                b"Off"
            };

            field
                .field_type(pdf_writer::types::FieldType::Button)
                .radio_value(Name(value))
                .radio_default_value(Name(default_value));
        }
    }

    /// A text field.
    /// Create a field of this type via [`FormField::text`](super::FormField::text).
    #[derive(Debug, Clone, Default)]
    pub struct Text {
        pub(super) variable_text: VariableText,
        pub(super) value: Option<String>,
        pub(super) default_value: Option<String>,
        pub(super) max_length: Option<i32>,
    }

    impl SerializableField for Text {
        type PreSerializeData = ();

        fn serialize_field<'a>(
            &self,
            field: &mut pdf_writer::writers::Field<'a>,
            _: Self::PreSerializeData,
        ) {
            field.field_type(pdf_writer::types::FieldType::Text);
            if let Some(value) = &self.value {
                field.text_value(TextStr(value));
            }
            if let Some(value) = &self.default_value {
                field.text_default_value(TextStr(value));
            }

            if let Some(len) = self.max_length {
                field.text_max_len(len);
            }

            self.variable_text.serialize(field);
        }
    }

    /// An option for a listbox or combobox.
    #[derive(Debug, Clone, Default)]
    pub struct ChoiceOption {
        /// The export value of the option.
        /// If display name is [`None`], this is used as the display name too.
        pub value: String,
        /// The user-facing name of the option.
        pub display_name: Option<String>,
    }

    impl ChoiceOption {
        /// Create a new choice option.
        pub fn new(value: String, display_name: Option<String>) -> Self {
            Self {
                value,
                display_name,
            }
        }

        fn serialize<'a>(&self, options: &mut pdf_writer::writers::ChoiceOptions<'a>) {
            match &self.display_name {
                Some(display_name) => options.export(TextStr(display_name), TextStr(&self.value)),
                None => options.option(TextStr(&self.value)),
            };
        }
    }

    /// A listbox.
    /// Create a field of this type via [`FormField::listbox`](super::FormField::listbox).
    #[derive(Debug, Clone, Default)]
    pub struct ListBox {
        pub(super) variable_text: VariableText,
        pub(super) value: Vec<usize>,
        pub(super) default_value: Vec<usize>,
        pub(super) options: Vec<ChoiceOption>,
    }

    impl ListBox {
        fn get_option_value<'a>(&'a self, index: usize) -> TextStr<'a> {
            self.options
                .get(index)
                .map(|option| TextStr(&option.value))
                .expect("listbox value index is greater than options length")
        }
    }

    impl SerializableField for ListBox {
        type PreSerializeData = ();

        fn serialize_field<'a>(
            &self,
            field: &mut pdf_writer::writers::Field<'a>,
            _: Self::PreSerializeData,
        ) {
            field.field_type(pdf_writer::types::FieldType::Choice);
            field.choice_indices(self.value.iter().map(|i| *i as i32));

            let mut value = self.value.iter().map(|i| self.get_option_value(*i));
            match self.value.len() {
                0 | 1 => field.choice_value(value.next()),
                _ => field.choice_values(value),
            };

            let mut default_value = self.default_value.iter().map(|i| self.get_option_value(*i));
            match self.default_value.len() {
                0 | 1 => field.choice_default_value(default_value.next()),
                _ => field.choice_default_values(default_value),
            };

            let mut options = field.choice_options();
            for opt in &self.options {
                opt.serialize(&mut options)
            }
            options.finish();

            self.variable_text.serialize(field);
        }
    }

    /// A combobox.
    /// Create a field of this type via [`FormField::combobox`](super::FormField::combobox).
    #[derive(Debug, Clone, Default)]
    pub struct ComboBox {
        pub(super) variable_text: VariableText,
        pub(super) value: Option<usize>,
        pub(super) default_value: Option<usize>,
        pub(super) options: Vec<ChoiceOption>,
    }

    impl ComboBox {
        fn get_option_value<'a>(&'a self, index: usize) -> TextStr<'a> {
            self.options
                .get(index)
                .map(|option| TextStr(&option.value))
                .expect("combobox value index is greater than options length")
        }
    }

    impl SerializableField for ComboBox {
        type PreSerializeData = ();

        fn serialize_field<'a>(
            &self,
            field: &mut pdf_writer::writers::Field<'a>,
            _: Self::PreSerializeData,
        ) {
            field.field_type(pdf_writer::types::FieldType::Choice);

            if let Some(i) = self.value {
                field.choice_indices([i as i32]);
            }

            let value = self.value.map(|i| self.get_option_value(i));
            field.choice_value(value);

            let default_value = self.default_value.map(|i| self.get_option_value(i));
            field.choice_default_value(default_value);

            let mut options = field.choice_options();
            for opt in &self.options {
                opt.serialize(&mut options)
            }
            options.finish();

            self.variable_text.serialize(field);
        }
    }

    /// Define which form fields to lock when signing.
    #[derive(Debug, Clone, Default, Hash, Eq, PartialEq)]
    pub enum SignatureLockFieldFilter {
        /// Lock all fields in the document.
        #[default]
        All,
        /// Lock only the fields with the given fully qualified names.
        Include(Vec<String>),
        /// Lock all fields in the document except the ones with the given fully qualified names.
        Exclude(Vec<String>),
    }

    impl SignatureLockFieldFilter {
        fn serialize(&self, lock_dict: &mut pdf_writer::writers::SignatureFieldLock) {
            match self {
                SignatureLockFieldFilter::All => {
                    lock_dict.action(pdf_writer::types::SignatureLockAction::All);
                }
                SignatureLockFieldFilter::Include(items) => {
                    lock_dict.action(pdf_writer::types::SignatureLockAction::Include);
                    lock_dict.fields(items.iter().map(|s| TextStr(s)));
                }
                SignatureLockFieldFilter::Exclude(items) => {
                    lock_dict.action(pdf_writer::types::SignatureLockAction::Exclude);
                    lock_dict.fields(items.iter().map(|s| TextStr(s)));
                }
            }
        }
    }

    /// A signature field.
    /// Create a field of this type via [`FormField::signature`](super::FormField::signature).
    #[derive(Debug, Clone, Default)]
    pub struct Signature {
        pub(super) field_filter: SignatureLockFieldFilter,
    }

    impl SerializableField for Signature {
        type PreSerializeData = Option<Ref>;

        fn pre_serialize(
            &self,
            sc: &mut SerializeContext,
            chunk_container: &mut ChunkContainer,
        ) -> Self::PreSerializeData {
            if sc.serialize_settings().pdf_version() >= PdfVersion::Pdf15 {
                let lock_dict_ref = sc.new_ref();
                let mut lock_dict = chunk_container
                    .non_stream
                    .fields
                    .signature_field_lock(lock_dict_ref);

                self.field_filter.serialize(&mut lock_dict);

                Some(lock_dict_ref)
            } else {
                None
            }
        }

        fn serialize_field<'a>(
            &self,
            field: &mut pdf_writer::writers::Field<'a>,
            lock_dict_ref: Self::PreSerializeData,
        ) {
            field.field_type(pdf_writer::types::FieldType::Signature);

            if let Some(_ref) = lock_dict_ref {
                field.signature_field_lock(_ref);
            };
        }
    }
}

/// Appearance of variable text fields (text, listbox, combbox).
pub mod variable_text {
    use pdf_writer::{types::Quadding, Buf};

    use crate::{
        chunk_container::ChunkContainer,
        content::{set_solid_fill, ContentColorSpace},
        graphics_state::ExtGState,
        num::NormalizedF32,
        paint::{InnerPaint, Paint},
        resource::ResourceDictionaryBuilder,
        serialize::SerializeContext,
        text::StandardFont,
        util::NameExt,
    };

    #[derive(Debug, Clone, Default)]
    pub(super) struct VariableText {
        pub(super) appearance: VariableAppearanceData,
        pub(super) text_alignment: TextAlignment,
    }

    impl VariableText {
        pub(super) fn serialize<'a>(&self, field: &mut pdf_writer::writers::Field<'a>) {
            if self.text_alignment != TextAlignment::default() {
                field.vartext_quadding(self.text_alignment.into());
            }

            let buf = self.appearance.serialized().expect(
                "variable text field must have its default appearance serialized separately first",
            );
            let str = pdf_writer::Str(buf);
            field.vartext_default_appearance(str);
        }
    }

    #[derive(Debug, Clone)]
    pub(super) enum VariableAppearanceData {
        Value(VariableAppearance),
        Serialized(Buf),
    }

    impl VariableAppearanceData {
        fn serialized(&self) -> Option<&[u8]> {
            match self {
                VariableAppearanceData::Value(_) => None,
                VariableAppearanceData::Serialized(buf) => Some(buf),
            }
        }
    }

    impl Default for VariableAppearanceData {
        fn default() -> Self {
            Self::Value(Default::default())
        }
    }

    /// Appearance of variable text fields.
    /// Defines how PDF processors should draw text when modifying the field's contents.
    #[derive(Debug, Clone)]
    pub struct VariableAppearance {
        /// The font family of the text.
        pub font: FormFont,
        /// The font size of the text.
        /// If set to 0, the PDF processor should automatically size it to fit.
        pub font_size: f32,
        /// The color of the text. Currently only solid colors are supported.
        pub paint: Option<Paint>,
        /// The opacity of the text.
        pub opacity: NormalizedF32,
    }

    impl VariableAppearance {
        pub(super) fn serialize(
            &self,
            sc: &mut SerializeContext,
            chunk_container: &mut ChunkContainer,
            rd_builder: &mut ResourceDictionaryBuilder,
        ) -> Buf {
            let identifier = match &self.font {
                // TODO support fully embedding type 0 fonts
                // FormFont::Embedded(font) => todo!(),
                FormFont::Standard(standard_font) => {
                    crate::text::FontIdentifier::Standard(*standard_font)
                }
            };
            let font_name = sc.register_font_identifier(identifier);
            let font_name = rd_builder.register_resource(font_name);

            let mut content = sc.new_content();
            content.set_font(font_name.to_pdf_name(), self.font_size);

            if self.opacity != NormalizedF32::ONE {
                let graphics_state = sc.register_resourceable(
                    chunk_container,
                    ExtGState::new().non_stroking_alpha(self.opacity),
                );
                let graphics_state = rd_builder.register_resource(graphics_state);
                content.set_parameters(graphics_state.to_pdf_name());
            }

            if let Some(paint) = &self.paint {
                match &paint.0 {
                    InnerPaint::Color(color) => {
                        let color = color.to_regular();
                        // Most readers only support device color spaces in the `/DA` field.
                        let color_space = color.color_space_prefer_device(sc);
                        let content_color_space = ContentColorSpace::from_color_space(
                            sc,
                            chunk_container,
                            rd_builder,
                            color_space.into(),
                        );
                        set_solid_fill(&mut content, content_color_space, &color.into());
                    }
                    _ => {
                        panic!("Only solid colors are supported on variable text");
                    }
                }
            }

            content.finish()
        }
    }

    impl Default for VariableAppearance {
        fn default() -> Self {
            Self {
                font: FormFont::Standard(StandardFont::Helvetica),
                font_size: 0.0,
                paint: Default::default(),
                opacity: NormalizedF32::ONE,
            }
        }
    }

    /// A font family used to fill out a form field.
    #[derive(Debug, Clone)]
    pub enum FormFont {
        /* TODO
        /// An embedded OpenType font, without subsetting.
        Embedded(Font),
        */
        /// One of the 14 standard type 1 PDF fonts.
        ///
        /// krilla doesn't support them in PDF 2.0 yet; see
        /// [`KrillaError::StandardFont`](crate::error::KrillaError::StandardFont).
        Standard(StandardFont),
    }

    /// The horizontal alignment of text.
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub enum TextAlignment {
        /// Left.
        #[default]
        Left,
        /// Center.
        Center,
        /// Right.
        Right,
    }

    impl From<TextAlignment> for Quadding {
        fn from(value: TextAlignment) -> Self {
            match value {
                TextAlignment::Left => Self::Left,
                TextAlignment::Center => Self::Center,
                TextAlignment::Right => Self::Right,
            }
        }
    }
}

// Visit all fields in a field tree
// Used to pre-process variable text fields.
trait Visit {
    fn visit(&mut self, context: &mut VisitContext);
}

struct VisitContext<'a> {
    sc: &'a mut SerializeContext,
    chunk_container: &'a mut ChunkContainer,
    rd_builder: &'a mut ResourceDictionaryBuilder,
}

impl Visit for FieldTree {
    fn visit(&mut self, context: &mut VisitContext) {
        self.fields.visit(context);
    }
}

impl Visit for Node {
    fn visit(&mut self, context: &mut VisitContext) {
        match self {
            Node::Group(field_group) => field_group.visit(context),
            Node::Leaf(field_kind) => field_kind.visit(context),
        }
    }
}

impl Visit for FieldGroup {
    fn visit(&mut self, context: &mut VisitContext) {
        self.fields.visit(context);
    }
}

impl Visit for FieldKind {
    fn visit(&mut self, context: &mut VisitContext) {
        #[allow(clippy::single_match)]
        match self {
            FieldKind::Text(form_field) => form_field.kind.variable_text.visit(context),
            FieldKind::ListBox(form_field) => form_field.kind.variable_text.visit(context),
            FieldKind::ComboBox(form_field) => form_field.kind.variable_text.visit(context),
            _ => {}
        }
    }
}

impl Visit for VariableText {
    fn visit(&mut self, context: &mut VisitContext) {
        if let VariableAppearanceData::Value(appearance) = &self.appearance {
            let buf = appearance.serialize(context.sc, context.chunk_container, context.rd_builder);
            self.appearance = VariableAppearanceData::Serialized(buf);
        }
    }
}

impl<T: Visit> Visit for Option<T> {
    fn visit(&mut self, context: &mut VisitContext) {
        if let Some(t) = self {
            t.visit(context);
        }
    }
}

impl<T: Visit> Visit for Vec<T> {
    fn visit(&mut self, context: &mut VisitContext) {
        self.iter_mut().for_each(|item| item.visit(context));
    }
}
