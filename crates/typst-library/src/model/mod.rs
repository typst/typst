//! Structuring elements that define the document model.

mod accessibility;
mod bibliography;
mod cite;
mod divider;
mod document;
mod emph;
mod endnote;
#[path = "enum.rs"]
mod enum_;
mod figure;
mod footnote;
mod form;
mod heading;
mod link;
mod list;
#[path = "numbering.rs"]
mod numbering_;
mod outline;
mod par;
mod quote;
mod reference;
mod strong;
mod table;
mod terms;
mod title;

pub use self::accessibility::*;
pub use self::bibliography::*;
pub use self::cite::*;
pub use self::divider::*;
pub use self::document::*;
pub use self::emph::*;
pub use self::endnote::*;
pub use self::enum_::*;
pub use self::figure::*;
pub use self::footnote::*;
pub use self::form::*;
pub use self::heading::*;
pub use self::link::*;
pub use self::list::*;
pub use self::numbering_::*;
pub use self::outline::*;
pub use self::par::*;
pub use self::quote::*;
pub use self::reference::*;
pub use self::strong::*;
pub use self::table::*;
pub use self::terms::*;
pub use self::title::*;

use crate::foundations::Scope;

/// Hook up all `model` definitions.
pub fn define(global: &mut Scope) {
    global.start_category(crate::Category::Model);
    global.define_elem::<DocumentElem>();
    global.define_elem::<ParElem>();
    global.define_elem::<ParbreakElem>();
    global.define_elem::<StrongElem>();
    global.define_elem::<EmphElem>();
    global.define_elem::<ListElem>();
    global.define_elem::<EnumElem>();
    global.define_elem::<TermsElem>();
    global.define_elem::<LinkElem>();
    global.define_elem::<TitleElem>();
    global.define_elem::<HeadingElem>();
    global.define_elem::<DividerElem>();
    global.define_elem::<FigureElem>();
    global.define_elem::<QuoteElem>();
    global.define_elem::<FootnoteElem>();
    global.define_elem::<EndnoteElem>();
    global.define_elem::<EndnotesElem>();
    global.define_elem::<OutlineElem>();
    global.define_elem::<RefElem>();
    global.define_elem::<CiteElem>();
    global.define_elem::<BibliographyElem>();
    global.define_elem::<TableElem>();
    global.define_elem::<FormElem>();
    global.define_func::<numbering>();
    global.reset_category();
}
