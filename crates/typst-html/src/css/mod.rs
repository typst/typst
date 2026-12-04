pub use encode::{CssWriter, Properties, PropertiesBuilder, ToCss};
pub use resolve::resolve_inline_styles;

mod encode;
mod resolve;
