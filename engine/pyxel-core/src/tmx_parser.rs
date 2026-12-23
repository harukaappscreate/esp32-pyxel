use std::fs::File;
use std::io::Read;

#[cfg(not(feature = "small_memory"))]
use serde::Deserialize;

use crate::settings::TILE_SIZE;
use crate::tilemap::{ImageSource, ImageTileCoord, RcTilemap, Tilemap};
use crate::utils::remove_whitespace;

const TMX_TILE_FLAG_MASK: u32 = 0xf000_0000;

#[cfg_attr(not(feature = "small_memory"), derive(Debug, Deserialize))]
struct Tileset {
    #[cfg_attr(not(feature = "small_memory"), serde(rename = "@firstgid"))]
    firstgid: u32,
    #[cfg_attr(not(feature = "small_memory"), serde(rename = "@columns"))]
    columns: Option<u32>,
}

#[cfg_attr(not(feature = "small_memory"), derive(Debug, Deserialize))]
struct LayerData {
    #[cfg_attr(not(feature = "small_memory"), serde(rename = "@encoding"))]
    encoding: String,
    #[cfg_attr(not(feature = "small_memory"), serde(rename = "#text"))]
    tiles: String,
}

#[cfg_attr(not(feature = "small_memory"), derive(Debug, Deserialize))]
struct Layer {
    #[cfg_attr(not(feature = "small_memory"), serde(rename = "@width"))]
    width: u32,
    #[cfg_attr(not(feature = "small_memory"), serde(rename = "@height"))]
    height: u32,
    data: LayerData,
}

#[cfg_attr(not(feature = "small_memory"), derive(Debug, Deserialize))]
#[cfg_attr(not(feature = "small_memory"), serde(rename = "map"))]
struct TmxMap {
    #[cfg_attr(not(feature = "small_memory"), serde(rename = "@tilewidth"))]
    tilewidth: u32,
    #[cfg_attr(not(feature = "small_memory"), serde(rename = "@tileheight"))]
    tileheight: u32,
    #[cfg_attr(not(feature = "small_memory"), serde(rename = "tileset", default))]
    tilesets: Vec<Tileset>,
    #[cfg_attr(not(feature = "small_memory"), serde(rename = "layer", default))]
    layers: Vec<Layer>,
}

pub fn parse_tmx(path: &str, layer_index: u32) -> Result<RcTilemap, String> {
    let err = |msg| format!("{msg} '{path}'");
    let mut file = File::open(path).map_err(|_| err("Failed to open file"))?;
    let mut tmx_text = String::new();
    file.read_to_string(&mut tmx_text)
        .map_err(|_| err("Failed to read file"))?;

    #[cfg(not(feature = "small_memory"))]
    let tmx: TmxMap = serde_xml_rs::from_str(&tmx_text).map_err(|_| err("Failed to parse file"))?;
    #[cfg(feature = "small_memory")]
    let tmx = read_map(&tmx_text).ok_or_else(|| err("Failed to parse file"))?;
    if tmx.tilewidth != TILE_SIZE || tmx.tileheight != TILE_SIZE {
        return Err(err("Invalid tile size in file"));
    }

    let tileset = tmx
        .tilesets
        .first()
        .ok_or_else(|| err("No tileset found in file"))?;
    let columns = tileset
        .columns
        .ok_or_else(|| err("No embedded tileset in file"))?;
    if columns == 0 {
        return Err(err("Invalid tileset columns in file"));
    }

    let layer = tmx
        .layers
        .get(layer_index as usize)
        .ok_or_else(|| format!("Layer {layer_index} not found in file '{path}'"))?;
    if layer.width == 0 || layer.height == 0 {
        return Err(err("Invalid layer dimensions in file"));
    }
    if layer.data.encoding != "csv" {
        return Err(err("Unsupported encoding in file"));
    }

    let tile_ids: Vec<u32> = remove_whitespace(&layer.data.tiles)
        .split(',')
        .map(|s| s.parse::<u32>().map_err(|_| err("Failed to parse file")))
        .collect::<Result<_, _>>()?;
    let expected_tile_count = usize::try_from(u64::from(layer.width) * u64::from(layer.height))
        .map_err(|_| err("Layer dimensions are too large in file"))?;
    if tile_ids.len() != expected_tile_count {
        return Err(err("Layer data size does not match dimensions in file"));
    }

    // Pyxel tiles store only image coordinates, so discard TMX transform flags.
    let tilemap = Tilemap::try_new(layer.width, layer.height, ImageSource::Index(0))
        .map_err(|_| err("Layer dimensions are too large in file"))?;
    let mut tilemap_ref = rc_mut!(tilemap);

    for (y, row) in tile_ids.chunks(layer.width as usize).enumerate() {
        for (x, &id) in row.iter().enumerate() {
            let id = (id & !TMX_TILE_FLAG_MASK).saturating_sub(tileset.firstgid);
            let tile_x = ImageTileCoord::try_from(id % columns)
                .map_err(|_| err("Tile coordinates are too large in file"))?;
            let tile_y = ImageTileCoord::try_from(id / columns)
                .map_err(|_| err("Tile coordinates are too large in file"))?;
            tilemap_ref.canvas.write_data(x, y, (tile_x, tile_y));
        }
    }

    drop(tilemap_ref);
    Ok(tilemap)
}

/// The same without an XML parser: only what is needed here.
#[cfg(feature = "small_memory")]
fn read_map(text: &str) -> Option<TmxMap> {
    fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
        let mut rest = tag;
        loop {
            // (name="value" or name='value', with spaces around "=" allowed)
            let eq = rest.find('=')?;
            let key = rest[..eq].trim_end().rsplit(char::is_whitespace).next()?;
            let value = rest[eq + 1..].trim_start();
            let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''))?;
            let end = value[1..].find(quote)? + 1;
            if key == name {
                return Some(&value[1..end]);
            }
            rest = &value[end + 1..];
        }
    }
    fn number(tag: &str, name: &str) -> Option<u32> {
        attr(tag, name)?.parse().ok()
    }

    let mut map = None;
    let mut groups = 0;
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        rest = &rest[start + 1..];
        if let Some(comment) = rest.strip_prefix("!--") {
            rest = &comment[comment.find("-->")? + 3..];
            continue;
        }
        let end = rest.find('>')?;
        let tag = &rest[..end];
        rest = &rest[end + 1..];
        let name = tag.trim_end_matches('/').split(char::is_whitespace).next()?;
        if name == "map" {
            map = Some(TmxMap {
                tilewidth: number(tag, "tilewidth")?,
                tileheight: number(tag, "tileheight")?,
                tilesets: Vec::new(),
                layers: Vec::new(),
            });
            continue;
        }
        match (name, &mut map) {
            ("group", _) if !tag.ends_with('/') => groups += 1,
            ("/group", _) => groups -= 1,
            ("tileset", Some(map)) => map.tilesets.push(Tileset {
                firstgid: number(tag, "firstgid")?,
                columns: number(tag, "columns"),
            }),
            ("layer", Some(map)) if groups == 0 => {
                let (inside, after) = rest.split_once("</layer>")?;
                rest = after;
                let data = &inside[inside.find("<data")? + 5..];
                let (data, tiles) = data.split_once('>')?;
                map.layers.push(Layer {
                    width: number(tag, "width")?,
                    height: number(tag, "height")?,
                    data: LayerData {
                        encoding: attr(data, "encoding")?.to_string(),
                        tiles: tiles.split_once("</data>")?.0.to_string(),
                    },
                });
            }
            _ => {}
        }
    }
    map
}

#[cfg(all(test, feature = "small_memory"))]
mod tests {
    #[test]
    fn reads_what_tiled_writes() {
        let m = super::read_map(
            "<?xml version=\"1.0\"?>\n<!-- <map> -->\n<map version='1.10' width=\"2\" tilewidth=\"8\" tileheight=\"8\">
             <tileset firstgid=\"1\" name=\"a = b\" columns=\"32\"><image source=\"x.png\"/></tileset>
             <group><layer width=\"9\" height=\"9\"><data encoding=\"csv\">1</data></layer></group>
             <layer id=\"1\" width=\"2\" height=\"1\"><properties/><data encoding=\"csv\">\n1,\n34\n</data></layer></map>",
        )
        .unwrap();
        assert_eq!((m.tilewidth, m.tileheight), (8, 8));
        assert_eq!((m.tilesets.len(), m.tilesets[0].firstgid, m.tilesets[0].columns), (1, 1, Some(32)));
        assert_eq!((m.layers.len(), m.layers[0].width, m.layers[0].height), (1, 2, 1));
        assert_eq!(m.layers[0].data.tiles.trim(), "1,\n34");
        assert!(super::read_map("<map tilewidth=\"8\">").is_none());
    }
}
