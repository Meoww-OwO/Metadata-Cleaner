use crate::assets::{BRAND_MARK_LIGHT_SVG, BRAND_MARK_SVG};
use crate::theme::Theme;
use gpui::{div, img, px, AnyElement, Image, ImageFormat, ImageSource, IntoElement, ParentElement, Styled};
use std::sync::{Arc, OnceLock};

pub const MARK_SIZE: f32 = 64.0;

fn dark_image() -> Arc<Image>
{
    static IMAGE: OnceLock<Arc<Image>> = OnceLock::new();
    IMAGE.get_or_init(|| Arc::new(Image::from_bytes(ImageFormat::Svg, BRAND_MARK_SVG.as_bytes().to_vec()))).clone()
}

fn light_image() -> Arc<Image>
{
    static IMAGE: OnceLock<Arc<Image>> = OnceLock::new();
    IMAGE.get_or_init(|| Arc::new(Image::from_bytes(ImageFormat::Svg, BRAND_MARK_LIGHT_SVG.as_bytes().to_vec()))).clone()
}

pub fn render_brand_mark(theme: &Theme) -> AnyElement
{
    let source = if theme.is_dark() { dark_image() } else { light_image() };
    div().size(px(MARK_SIZE)).flex_none().child(img(ImageSource::Image(source)).size(px(MARK_SIZE))).into_any_element()
}
