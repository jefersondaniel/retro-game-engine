//! Example-owned Kenney TextureAtlas XML loader.
//!
//! Kenney calls its sheet description a "TextureAtlas": an XML list of named
//! rectangles in one image. In this engine that is a sprite sheet (named
//! rectangles of one image), not an `Atlas` (separate images the engine
//! packs), so the loader turns it into sprite regions.
//!
//! This module intentionally lives in the example crate. It demonstrates the
//! custom loader contract without making Kenney XML a built-in engine format.

use std::io::Read;

use engine::prelude::*;
use quick_xml::events::Event;
use quick_xml::Reader;

#[derive(Debug)]
pub struct KenneyAtlasData {
    pub image: Image,
    pub frames: Vec<KenneyFrame>,
}

impl Asset for KenneyAtlasData {}

impl KenneyAtlasData {
    pub fn rect(&self, name: &str) -> anyhow::Result<SpriteRegionRect> {
        self.frames
            .iter()
            .find(|frame| frame.name == name)
            .map(|frame| frame.rect)
            .ok_or_else(|| anyhow::anyhow!("Kenney atlas frame {name:?} was not found"))
    }
}

#[derive(Debug, Clone)]
pub struct KenneyFrame {
    pub name: String,
    pub rect: SpriteRegionRect,
}

#[derive(Debug, Clone, Copy)]
pub struct KenneyAtlasLoader;

impl Loader for KenneyAtlasLoader {
    type Output = KenneyAtlasData;

    fn extensions(&self) -> &'static [&'static str] {
        &["xml"]
    }

    fn load(&self, mut stream: StreamPayload, deps: &LoadDeps) -> anyhow::Result<KenneyAtlasData> {
        let mut xml = String::new();
        stream.read_to_string(&mut xml)?;
        parse_kenney_atlas(&xml, deps)
    }
}

fn parse_kenney_atlas(xml: &str, deps: &LoadDeps) -> anyhow::Result<KenneyAtlasData> {
    let parsed = parse_kenney_metadata(xml)?;
    let image = deps.load_image(AssetPath::relative(parsed.image_path))?;
    Ok(KenneyAtlasData {
        image,
        frames: parsed.frames,
    })
}

struct ParsedKenneyAtlas {
    image_path: String,
    frames: Vec<KenneyFrame>,
}

fn parse_kenney_metadata(xml: &str) -> anyhow::Result<ParsedKenneyAtlas> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut image_path = None;
    let mut frames = Vec::new();

    loop {
        match reader.read_event()? {
            Event::Start(element) | Event::Empty(element)
                if element.name().as_ref() == b"TextureAtlas" =>
            {
                for attribute in element.attributes() {
                    let attribute = attribute?;
                    if attribute.key.as_ref() == b"imagePath" {
                        let path = attribute.decode_and_unescape_value(reader.decoder())?;
                        image_path = Some(path.into_owned());
                    }
                }
            }
            Event::Start(element) | Event::Empty(element)
                if element.name().as_ref() == b"SubTexture" =>
            {
                frames.push(parse_frame(&reader, &element)?);
            }
            Event::Eof => break,
            _ => {}
        }
    }

    let image_path =
        image_path.ok_or_else(|| anyhow::anyhow!("Kenney atlas XML is missing imagePath"))?;
    if frames.is_empty() {
        anyhow::bail!("Kenney atlas XML has no SubTexture entries");
    }
    Ok(ParsedKenneyAtlas { image_path, frames })
}

fn parse_frame(
    reader: &Reader<&[u8]>,
    element: &quick_xml::events::BytesStart<'_>,
) -> anyhow::Result<KenneyFrame> {
    let mut name = None;
    let mut x = None;
    let mut y = None;
    let mut width = None;
    let mut height = None;

    for attribute in element.attributes() {
        let attribute = attribute?;
        let value = attribute.decode_and_unescape_value(reader.decoder())?;
        match attribute.key.as_ref() {
            b"name" => name = Some(value.into_owned()),
            b"x" => x = Some(value.parse::<u32>()?),
            b"y" => y = Some(value.parse::<u32>()?),
            b"width" => width = Some(value.parse::<u32>()?),
            b"height" => height = Some(value.parse::<u32>()?),
            _ => {}
        }
    }

    let name = name.ok_or_else(|| anyhow::anyhow!("SubTexture is missing name"))?;
    let rect = SpriteRegionRect::new(
        x.ok_or_else(|| anyhow::anyhow!("SubTexture {name:?} is missing x"))?,
        y.ok_or_else(|| anyhow::anyhow!("SubTexture {name:?} is missing y"))?,
        width.ok_or_else(|| anyhow::anyhow!("SubTexture {name:?} is missing width"))?,
        height.ok_or_else(|| anyhow::anyhow!("SubTexture {name:?} is missing height"))?,
    )?;
    Ok(KenneyFrame { name, rect })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_subtexture_rects() {
        let xml = r#"<TextureAtlas imagePath="sheet.png">
            <SubTexture name="idle" x="1" y="2" width="3" height="4"/>
        </TextureAtlas>"#;
        let parsed = parse_kenney_metadata(xml).expect("metadata parses");
        assert_eq!(parsed.image_path, "sheet.png");
        assert_eq!(parsed.frames[0].name, "idle");
        assert_eq!(
            parsed.frames[0].rect,
            SpriteRegionRect::new(1, 2, 3, 4).unwrap()
        );
    }
}
