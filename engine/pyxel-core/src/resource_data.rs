#[cfg(not(feature = "small_memory"))]
use serde::{Deserialize, Serialize};

use crate::image::{Color, Image, RcImage};
use crate::music::{Music, RcMusic};
use crate::pyxel::{self, Pyxel};
use crate::settings::NUM_SOUNDS;
use crate::sound::{RcSound, Sound, SoundEffect, SoundNote, SoundSpeed, SoundTone, SoundVolume};
use crate::tilemap::{ImageSource, ImageTileCoord, RcTilemap, Tilemap};
use crate::utils::{compress_vec2, expand_vec2, trim_empty_vec};

#[derive(Clone)]
#[cfg_attr(not(feature = "small_memory"), derive(Serialize, Deserialize))]
struct ImageData {
    width: u32,
    height: u32,
    data: Vec<Vec<Color>>,
}

impl ImageData {
    fn from_image(image: &RcImage) -> Self {
        let image = rc_ref!(image);
        let width = image.width();
        let height = image.height();

        let data: Vec<Vec<_>> = image
            .canvas
            .data
            .chunks(width as usize)
            .map(<[Color]>::to_vec)
            .collect();
        let data = compress_vec2(&data);

        Self {
            width,
            height,
            data,
        }
    }

    fn to_image(&self) -> RcImage {
        let data = expand_vec2(&self.data, self.height as usize, self.width as usize);
        let image = Image::new(self.width, self.height);
        for (pixel, &value) in rc_mut!(image).canvas.data.iter_mut().zip(data) {
            *pixel = value;
        }
        image
    }

    fn validate(&self, index: usize) -> Result<(), String> {
        validate_grid("images", index, self.width, self.height, &self.data, 1)
    }
}

#[derive(Clone)]
#[cfg_attr(not(feature = "small_memory"), derive(Serialize, Deserialize))]
struct TilemapData {
    width: u32,
    height: u32,
    imgsrc: u32,
    data: Vec<Vec<ImageTileCoord>>,
}

impl TilemapData {
    fn from_tilemap(tilemap: &RcTilemap) -> Self {
        rc_mut!(tilemap).canvas.fill_in();
        let tilemap = rc_ref!(tilemap);
        let width = tilemap.width();
        let height = tilemap.height();
        let imgsrc = match &tilemap.imgsrc {
            ImageSource::Index(value) => *value,
            ImageSource::Image(_) => 0,
        };

        let data: Vec<Vec<_>> = tilemap
            .canvas
            .data
            .chunks(width as usize)
            .map(|row| row.iter().flat_map(|(tx, ty)| [*tx, *ty]).collect())
            .collect();
        let data = compress_vec2(&data);

        Self {
            width,
            height,
            imgsrc,
            data,
        }
    }

    fn to_tilemap(&self) -> RcTilemap {
        if self.data.iter().flatten().all(|&v| v == 0) {
            return Tilemap::blank(self.width, self.height, ImageSource::Index(self.imgsrc));
        }
        let mut coords = expand_vec2(&self.data, self.height as usize, (self.width * 2) as usize);
        let tilemap = Tilemap::new(self.width, self.height, ImageSource::Index(self.imgsrc));
        for tile in &mut rc_mut!(tilemap).canvas.data {
            *tile = (*coords.next().unwrap(), *coords.next().unwrap());
        }
        tilemap
    }

    fn validate(&self, index: usize, image_count: usize) -> Result<(), String> {
        validate_grid("tilemaps", index, self.width, self.height, &self.data, 2)?;
        self.validate_imgsrc(index, image_count)
    }

    fn validate_imgsrc(&self, index: usize, image_count: usize) -> Result<(), String> {
        if self.imgsrc as usize >= image_count {
            return Err(format!(
                "Invalid resource data: tilemaps[{index}].imgsrc {} is out of range 0..{image_count}",
                self.imgsrc
            ));
        }
        Ok(())
    }
}

#[derive(Clone)]
#[cfg_attr(not(feature = "small_memory"), derive(Serialize, Deserialize))]
struct SoundData {
    notes: Vec<SoundNote>,
    tones: Vec<SoundTone>,
    volumes: Vec<SoundVolume>,
    effects: Vec<SoundEffect>,
    speed: SoundSpeed,
}

impl SoundData {
    fn from_sound(sound: &RcSound) -> Self {
        let sound = audio_ref!(sound);
        Self {
            notes: sound.notes.clone(),
            tones: sound.tones.clone(),
            volumes: sound.volumes.clone(),
            effects: sound.effects.clone(),
            speed: sound.speed,
        }
    }

    fn to_sound(&self) -> RcSound {
        let rc = Sound::new();
        let mut sound = audio_mut!(rc);
        sound.notes.clone_from(&self.notes);
        sound.tones.clone_from(&self.tones);
        sound.volumes.clone_from(&self.volumes);
        sound.effects.clone_from(&self.effects);
        sound.speed = self.speed;
        drop(sound);
        rc
    }

    fn validate(&self, index: usize) -> Result<(), String> {
        Sound::validate_speed(self.speed).map_err(|_| {
            format!("Invalid resource data: sounds[{index}].speed must be greater than 0")
        })
    }
}

#[derive(Clone)]
#[cfg_attr(not(feature = "small_memory"), derive(Serialize, Deserialize))]
struct MusicData {
    seqs: Vec<Vec<u32>>,
}

impl MusicData {
    fn from_music(music: &RcMusic) -> Self {
        let music = audio_ref!(music);
        let seqs = trim_empty_vec(&music.seqs);
        Self { seqs }
    }

    fn to_music(&self) -> RcMusic {
        let rc = Music::new();
        audio_mut!(rc).seqs = trim_empty_vec(&self.seqs);
        rc
    }
}

#[derive(Clone)]
#[cfg_attr(not(feature = "small_memory"), derive(Serialize, Deserialize))]
pub struct ResourceData {
    pub format_version: u32,
    images: Vec<ImageData>,
    tilemaps: Vec<TilemapData>,
    sounds: Vec<SoundData>,
    musics: Vec<MusicData>,
}

impl ResourceData {
    #[cfg(not(feature = "small_memory"))]
    pub fn from_toml(toml_text: &str) -> Result<Self, String> {
        toml::from_str(toml_text).map_err(|_| "Failed to parse resource data".to_string())
    }

    pub fn from_runtime(
        _pyxel: &Pyxel,
        exclude_images: bool,
        exclude_tilemaps: bool,
        exclude_sounds: bool,
        exclude_musics: bool,
    ) -> Self {
        Self {
            format_version: 1, // Write as the oldest format version for backward compatibility
            images: if exclude_images {
                Vec::new()
            } else {
                pyxel::images().iter().map(ImageData::from_image).collect()
            },
            tilemaps: if exclude_tilemaps {
                Vec::new()
            } else {
                pyxel::tilemaps()
                    .iter()
                    .map(TilemapData::from_tilemap)
                    .collect()
            },
            sounds: if exclude_sounds {
                Vec::new()
            } else {
                pyxel::sounds().iter().map(SoundData::from_sound).collect()
            },
            musics: if exclude_musics {
                Vec::new()
            } else {
                pyxel::musics().iter().map(MusicData::from_music).collect()
            },
        }
    }

    pub fn to_runtime(
        &self,
        _pyxel: &Pyxel,
        exclude_images: bool,
        exclude_tilemaps: bool,
        exclude_sounds: bool,
        exclude_musics: bool,
    ) -> Result<(), String> {
        // A failure in any selected bank must leave all live banks unchanged.
        if !exclude_images {
            for (index, image) in self.images.iter().enumerate() {
                image.validate(index)?;
            }
        }

        let image_count = if !exclude_images && !self.images.is_empty() {
            self.images.len()
        } else {
            pyxel::images().len()
        };
        if !exclude_tilemaps {
            for (index, tilemap) in self.tilemaps.iter().enumerate() {
                tilemap.validate(index, image_count)?;
            }
        }

        if !exclude_sounds {
            for (index, sound) in self.sounds.iter().enumerate() {
                sound.validate(index)?;
            }
        }

        // (For boards with little memory: let go of what will be replaced, and
        // do not create it only for that. What the program added stays.)
        fn begin<T: Clone>(all: &mut Vec<T>, n: usize) -> Vec<T> {
            let more = all.split_off(n.min(all.len()));
            all.clear();
            more
        }
        let more_sounds = if exclude_sounds || self.sounds.is_empty() { Vec::new() } else { begin(&mut pyxel::sounds(), NUM_SOUNDS as usize) };
        if !exclude_tilemaps && !self.tilemaps.is_empty() {
            pyxel::set_tilemaps(Vec::new());
        }
        if !exclude_images && !self.images.is_empty() {
            pyxel::set_images(Vec::new());
        }

        let images = (!exclude_images && !self.images.is_empty())
            .then(|| self.images.iter().map(ImageData::to_image).collect());
        let tilemaps = (!exclude_tilemaps && !self.tilemaps.is_empty())
            .then(|| self.tilemaps.iter().map(TilemapData::to_tilemap).collect());
        let sounds = (!exclude_sounds && !self.sounds.is_empty())
            .then(|| self.sounds.iter().map(SoundData::to_sound).collect());
        let musics = (!exclude_musics && !self.musics.is_empty())
            .then(|| self.musics.iter().map(MusicData::to_music).collect());

        macro_rules! restore {
            ($data:expr, $accessor:expr) => {
                if let Some(data) = $data {
                    *$accessor() = data;
                }
            };
        }

        restore!(images, pyxel::images);
        restore!(tilemaps, pyxel::tilemaps);
        restore!(sounds, pyxel::sounds);
        pyxel::sounds().extend(more_sounds);
        restore!(musics, pyxel::musics);
        Ok(())
    }

    #[cfg(not(feature = "small_memory"))]
    pub fn to_toml(&self) -> Result<String, String> {
        // A tilemap-only resource resolves its image indices when it is loaded.
        if !self.images.is_empty() {
            for (index, tilemap) in self.tilemaps.iter().enumerate() {
                tilemap.validate_imgsrc(index, self.images.len())?;
            }
        }
        Ok(toml::to_string(self).unwrap())
    }
}

/// Reads the resource data bit by bit, straight into the numbers. (The `toml`
/// crate needs some 40 bytes for each byte of the text, and the text has two or
/// three for each pixel.) It understands the TOML that Pyxel writes: tables,
/// integers and arrays of them; it skips the values of unknown keys.
#[cfg(feature = "small_memory")]
mod reader {
    use std::io::{BufRead, BufReader, Read};

    use super::{ImageData, MusicData, ResourceData, SoundData, TilemapData};

    struct Toml<R: Read>(BufReader<R>);

    type Got<T> = Option<T>; // None: not what is expected

    impl<R: Read> Toml<R> {
        fn peek(&mut self) -> Got<Option<u8>> {
            Some(self.0.fill_buf().ok()?.first().copied())
        }

        /// The next byte that is not space or a comment, None at the end.
        fn next(&mut self) -> Got<Option<u8>> {
            let mut comment = false;
            loop {
                match self.peek()? {
                    Some(b'\n') => comment = false,
                    Some(b'#') => comment = true,
                    Some(c) if comment || c.is_ascii_whitespace() => {}
                    c => return Some(c),
                }
                self.0.consume(1);
            }
        }

        fn take(&mut self, c: u8) -> Got<()> {
            (self.next()? == Some(c)).then(|| self.0.consume(1))
        }

        /// The text up to `end` (which is taken too).
        fn until(&mut self, end: u8) -> Got<String> {
            let mut text = Vec::new();
            self.0.read_until(end, &mut text).ok()?;
            (text.pop()? == end).then_some(())?;
            String::from_utf8(text).ok()
        }

        fn number<T: TryFrom<i64>>(&mut self) -> Got<T> {
            let first = self.next()?;
            let minus = first == Some(b'-');
            if minus || first == Some(b'+') {
                self.0.consume(1);
            }
            let mut value: Option<i64> = None;
            while let Some(c) = self.peek()? {
                match c {
                    b'0'..=b'9' => {
                        let v = value.unwrap_or(0).checked_mul(10)?;
                        value = Some(v.checked_add(i64::from(c - b'0'))?);
                    }
                    b'_' if value.is_some() => {}
                    b'.' | b'a'..=b'z' | b'A'..=b'Z' => return None,
                    _ => break,
                }
                self.0.consume(1);
            }
            let value = value?;
            T::try_from(if minus { -value } else { value }).ok()
        }

        fn list<T>(&mut self, mut one: impl FnMut(&mut Self) -> Got<T>) -> Got<Vec<T>> {
            self.take(b'[')?;
            let mut list = Vec::new();
            while self.next()? != Some(b']') {
                list.push(one(self)?);
                if self.next()? != Some(b',') {
                    break;
                }
                self.take(b',')?;
            }
            self.take(b']')?;
            Some(list)
        }

        fn numbers<T: TryFrom<i64>>(&mut self) -> Got<Vec<T>> {
            let mut v = self.list(Self::number)?;
            v.shrink_to_fit();
            Some(v)
        }

        fn skip(&mut self) -> Got<()> {
            match self.next()?? {
                b'[' => self.list(Self::skip).map(|_| ()),
                quote @ (b'"' | b'\'') => {
                    self.0.consume(1);
                    while self.until(quote)?.ends_with('\\') && quote == b'"' {}
                    Some(())
                }
                b'{' => None,
                _ => {
                    while !matches!(self.peek()?, None | Some(b'\n' | b',' | b']' | b'#')) {
                        self.0.consume(1);
                    }
                    Some(())
                }
            }
        }
    }

    impl ResourceData {
        pub fn from_reader(file: impl Read) -> Result<Self, String> {
            let mut data = ResourceData {
                format_version: 0,
                images: Vec::new(),
                tilemaps: Vec::new(),
                sounds: Vec::new(),
                musics: Vec::new(),
            };
            let mut text = Toml(BufReader::with_capacity(4096, file));
            read(&mut text, &mut data).ok_or_else(|| "Failed to parse resource data".to_string())?;
            if data.format_version == 0 {
                return Err("Failed to parse resource format version".to_string());
            }
            Ok(data)
        }
    }

    fn read(t: &mut Toml<impl Read>, d: &mut ResourceData) -> Got<()> {
        let mut table = String::new();
        while let Some(c) = t.next()? {
            if c == b'[' {
                table = t.until(b'\n')?.trim().to_string();
                match table.as_str() {
                    "[[images]]" => {
                        d.images.push(ImageData { width: 0, height: 0, data: Vec::new() });
                    }
                    "[[tilemaps]]" => {
                        d.tilemaps.push(TilemapData { width: 0, height: 0, imgsrc: 0, data: Vec::new() });
                    }
                    "[[sounds]]" => d.sounds.push(SoundData {
                        notes: Vec::new(),
                        tones: Vec::new(),
                        volumes: Vec::new(),
                        effects: Vec::new(),
                        speed: 0,
                    }),
                    "[[musics]]" => d.musics.push(MusicData { seqs: Vec::new() }),
                    _ => {}
                }
                continue;
            }
            let key = t.until(b'=')?;
            match (table.as_str(), key.trim()) {
                ("", "format_version") => d.format_version = t.number()?,
                // (An empty bank: images = [])
                ("", _) => t.skip()?,
                ("[[images]]", "width") => d.images.last_mut()?.width = t.number()?,
                ("[[images]]", "height") => d.images.last_mut()?.height = t.number()?,
                ("[[images]]", "data") => d.images.last_mut()?.data = t.list(Toml::numbers)?,
                ("[[tilemaps]]", "width") => d.tilemaps.last_mut()?.width = t.number()?,
                ("[[tilemaps]]", "height") => d.tilemaps.last_mut()?.height = t.number()?,
                ("[[tilemaps]]", "imgsrc") => d.tilemaps.last_mut()?.imgsrc = t.number()?,
                ("[[tilemaps]]", "data") => d.tilemaps.last_mut()?.data = t.list(Toml::numbers)?,
                ("[[sounds]]", "notes") => d.sounds.last_mut()?.notes = t.numbers()?,
                ("[[sounds]]", "tones") => d.sounds.last_mut()?.tones = t.numbers()?,
                ("[[sounds]]", "volumes") => d.sounds.last_mut()?.volumes = t.numbers()?,
                ("[[sounds]]", "effects") => d.sounds.last_mut()?.effects = t.numbers()?,
                ("[[sounds]]", "speed") => d.sounds.last_mut()?.speed = t.number()?,
                ("[[musics]]", "seqs") => d.musics.last_mut()?.seqs = t.list(Toml::numbers)?,
                _ => t.skip()?,
            }
        }
        Some(())
    }

    #[cfg(test)]
    mod tests {
        use super::super::*;

        #[test]
        fn reads_what_the_toml_crate_reads() {
            let text = "# made by hand\nformat_version = 4\nnote = \"a \\\" [ # b\"\nx = [1.5, [true]] # y\n\n[[images]]\nwidth = 3\nheight = 2\ndata = [[1, 2],\n [ 3 , ], [0]]\n\n[[tilemaps]]\nwidth=2\nheight=1\nimgsrc = 1\ndata = [[4, 0]]\n[[sounds]]\nnotes = [-1, 1_0]\ntones = []\nvolumes = [7]\neffects = [0]\nspeed = 30\n[[sounds]]\nspeed = 1\n[[musics]]\nseqs = [[1,2],[],[3]]";
            let d = ResourceData::from_reader(text.as_bytes()).unwrap();
            assert_eq!(d.format_version, 4);
            assert_eq!((d.images[0].width, d.images[0].height), (3, 2));
            assert_eq!(d.images[0].data, vec![vec![1, 2], vec![3], vec![0]]);
            assert_eq!((d.tilemaps[0].imgsrc, &d.tilemaps[0].data), (1, &vec![vec![4, 0]]));
            assert_eq!((&d.sounds[0].notes, d.sounds[0].speed), (&vec![-1, 10], 30));
            assert_eq!((d.sounds.len(), d.sounds[1].speed), (2, 1));
            assert_eq!(d.musics[0].seqs, vec![vec![1, 2], vec![], vec![3]]);
            for bad in ["", "format_version = 1\n[[images]]\nwidth = x", "format_version = 1\n[[images]]\ndata = [[1, 2", "format_version = 1\n[[images]]\ndata = [[1 2]]", "format_version = 1\n[[images]]\ndata = [[256]]"] {
                assert!(ResourceData::from_reader(bad.as_bytes()).is_err(), "{bad}");
            }
        }

        /// All files of PYXRES_DIR: the same as with the `toml` crate (as JSON,
        /// made by a script: name.pyxres and name.json).
        #[test]
        fn reads_real_files() {
            let Ok(dir) = std::env::var("PYXRES_DIR") else { return };
            for f in std::fs::read_dir(dir).unwrap() {
                let path = f.unwrap().path();
                if path.extension().is_some_and(|e| e == "pyxres") {
                    let mut zip = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
                    let d = ResourceData::from_reader(zip.by_name("pyxel_resource.toml").unwrap()).unwrap();
                    let real: serde_json::Value =
                        serde_json::from_str(&std::fs::read_to_string(path.with_extension("json")).unwrap()).unwrap();
                    let mine = serde_json::json!({
                        "format_version": d.format_version,
                        "images": d.images.iter().map(|i| serde_json::json!({"width": i.width, "height": i.height, "data": i.data})).collect::<Vec<_>>(),
                        "tilemaps": d.tilemaps.iter().map(|i| serde_json::json!({"width": i.width, "height": i.height, "imgsrc": i.imgsrc, "data": i.data})).collect::<Vec<_>>(),
                        "sounds": d.sounds.iter().map(|s| serde_json::json!({"notes": s.notes, "tones": s.tones, "volumes": s.volumes, "effects": s.effects, "speed": s.speed})).collect::<Vec<_>>(),
                        "musics": d.musics.iter().map(|m| serde_json::json!({"seqs": m.seqs})).collect::<Vec<_>>(),
                    });
                    for k in ["format_version", "images", "tilemaps", "sounds", "musics"] {
                        assert_eq!(real.get(k).unwrap_or(&serde_json::json!([])), &mine[k], "{path:?} {k}");
                    }
                    println!("triangles, the same: {path:?}");
                }
            }
        }
    }
}

fn validate_grid<T>(
    bank: &str,
    index: usize,
    width: u32,
    height: u32,
    data: &[Vec<T>],
    values_per_cell: u32,
) -> Result<(), String> {
    if width == 0 || height == 0 {
        return Err(format!(
            "Invalid resource data: {bank}[{index}] dimensions must be greater than 0"
        ));
    }
    if width.checked_mul(height).is_none() {
        return Err(format!(
            "Invalid resource data: {bank}[{index}] dimensions are too large"
        ));
    }
    let row_width = width
        .checked_mul(values_per_cell)
        .ok_or_else(|| format!("Invalid resource data: {bank}[{index}] row width is too large"))?
        as usize;

    if data.is_empty() {
        return Err(format!(
            "Invalid resource data: {bank}[{index}].data must not be empty"
        ));
    }
    if data.len() > height as usize {
        return Err(format!(
            "Invalid resource data: {bank}[{index}].data has {} rows, maximum is {height}",
            data.len()
        ));
    }

    for (row_index, row) in data.iter().enumerate() {
        if row.is_empty() {
            return Err(format!(
                "Invalid resource data: {bank}[{index}].data[{row_index}] must not be empty"
            ));
        }
        if row.len() > row_width {
            return Err(format!(
                "Invalid resource data: {bank}[{index}].data[{row_index}] has {} values, maximum is {row_width}",
                row.len()
            ));
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_grid_rejects_empty_row() {
        assert_eq!(
            validate_grid::<u8>("images", 0, 1, 1, &[vec![]], 1),
            Err("Invalid resource data: images[0].data[0] must not be empty".to_string())
        );
    }

    #[test]
    fn test_grid_rejects_dimension_overflow_before_allocation() {
        assert_eq!(
            validate_grid("images", 0, 65536, 65536, &[vec![0_u8]], 1),
            Err("Invalid resource data: images[0] dimensions are too large".to_string())
        );
    }
}
