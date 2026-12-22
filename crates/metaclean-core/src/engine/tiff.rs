use super::EngineError;
use crate::outcome::MetadataSnapshot;
use std::collections::BTreeMap;

const BYTE_ORDER_LE: [u8; 2] = *b"II";
const BYTE_ORDER_BE: [u8; 2] = *b"MM";
const TIFF_MAGIC: u16 = 42;
const HEADER_BYTES: usize = 8;
const IFD0_OFFSET_POS: usize = 4;
const ENTRY_BYTES: usize = 12;
const VALUE_FIELD_BYTES: usize = 4;
const VALUE_FIELD_POS: usize = 8;
const MAX_IFDS: usize = 64;
const MAX_ENTRIES: usize = 4096;
const MAX_TEXT_CHARS: usize = 160;
const RATIONAL_BYTES: usize = 8;
const TAG_TYPE_SHORT_BYTES: usize = 2;
const TAG_TYPE_LONG_BYTES: usize = 4;

const TAG_IMAGE_WIDTH: u16 = 0x0100;
const TAG_IMAGE_LENGTH: u16 = 0x0101;
const TAG_IMAGE_DESCRIPTION: u16 = 0x010E;
const TAG_MAKE: u16 = 0x010F;
const TAG_MODEL: u16 = 0x0110;
const TAG_ORIENTATION: u16 = 0x0112;
const TAG_X_RESOLUTION: u16 = 0x011A;
const TAG_Y_RESOLUTION: u16 = 0x011B;
const TAG_RESOLUTION_UNIT: u16 = 0x0128;
const TAG_SOFTWARE: u16 = 0x0131;
const TAG_DATE_TIME: u16 = 0x0132;
const TAG_ARTIST: u16 = 0x013B;
const TAG_HOST_COMPUTER: u16 = 0x013C;
const TAG_XML_PACKET: u16 = 0x02BC;
const TAG_ICC_PROFILE: u16 = 0x8773;
const TAG_EXIF_IFD: u16 = 0x8769;
const TAG_GPS_IFD: u16 = 0x8825;
const TAG_IPTC: u16 = 0x83BB;
const TAG_PHOTOSHOP: u16 = 0x8649;
const TAG_COPYRIGHT: u16 = 0x8298;
const TAG_XP_START: u16 = 0x9C9B;
const TAG_XP_END: u16 = 0x9C9F;
const TAG_EXIF_VERSION: u16 = 0x9000;
const TAG_FLASHPIX_VERSION: u16 = 0xA000;
const TAG_COLOR_SPACE: u16 = 0xA001;
const TAG_PIXEL_X_DIMENSION: u16 = 0xA002;
const TAG_PIXEL_Y_DIMENSION: u16 = 0xA003;
const TAG_COMPONENTS_CONFIGURATION: u16 = 0x9101;
const TAG_COMPRESSED_BITS_PER_PIXEL: u16 = 0x9102;

const TYPE_ASCII: u16 = 2;
const TYPE_SHORT: u16 = 3;
const TYPE_LONG: u16 = 4;
const TYPE_RATIONAL: u16 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ByteOrder
{
    Little,
    Big,
}

#[derive(Debug, Clone, Copy)]
struct Header
{
    order: ByteOrder,
    first_ifd: u32,
}

#[derive(Debug, Clone)]
struct Entry
{
    tag: u16,
    field_type: u16,
    count: u32,
    raw: [u8; ENTRY_BYTES],
}

#[derive(Debug, Clone)]
struct Ifd
{
    offset: usize,
    entries: Vec<Entry>,
    next: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IfdKind
{
    Primary,
    Exif,
    Gps,
}

struct SanitizeFlags
{
    orientation: bool,
    color_profile: bool,
    resolution: bool,
}

struct RewriteState
{
    flags: SanitizeFlags,
    output: Vec<u8>,
    changed: bool,
}

pub fn inspect_bytes(data: &[u8]) -> Result<MetadataSnapshot, EngineError>
{
    let header = parse_header(data)?;
    let mut tags = BTreeMap::new();
    let mut visited = Vec::new();
    let mut current = header.first_ifd;
    let mut index = 0usize;
    while current != 0
    {
        if index >= MAX_IFDS || visited.contains(&current)
        {
            break;
        }
        visited.push(current);
        let ifd = parse_ifd(data, header, current)?;
        collect_ifd(&ifd, data, header, IfdKind::Primary, &mut tags);
        if let Some(exif_offset) = find_long_value(&ifd, header, TAG_EXIF_IFD)
            && let Ok(exif) = parse_ifd(data, header, exif_offset)
        {
            collect_ifd(&exif, data, header, IfdKind::Exif, &mut tags);
        }
        if let Some(gps_offset) = find_long_value(&ifd, header, TAG_GPS_IFD)
            && let Ok(gps) = parse_ifd(data, header, gps_offset)
        {
            collect_ifd(&gps, data, header, IfdKind::Gps, &mut tags);
        }
        current = ifd.next;
        index += 1;
    }
    Ok(MetadataSnapshot { tags })
}

pub fn sanitize(data: &[u8], preserve_orientation: bool, preserve_color_profile: bool, preserve_resolution: bool) -> Result<Option<Vec<u8>>, EngineError>
{
    let header = parse_header(data)?;
    let mut state = RewriteState { flags: SanitizeFlags { orientation: preserve_orientation, color_profile: preserve_color_profile, resolution: preserve_resolution }, output: data.to_vec(), changed: false };
    let mut chain = Vec::new();
    let mut visited = Vec::new();
    let mut current = header.first_ifd;
    let mut index = 0usize;
    while current != 0
    {
        if index >= MAX_IFDS || visited.contains(&current)
        {
            break;
        }
        visited.push(current);
        let ifd = parse_ifd(data, header, current)?;
        chain.push(rebuild_ifd(&ifd, data, header, IfdKind::Primary, &mut state)?);
        current = ifd.next;
        index += 1;
    }
    if !state.changed
    {
        return Ok(None);
    }
    wire_chain(&mut state.output, header, &chain);
    let first = chain.first().copied().unwrap_or(0);
    patch_u32(&mut state.output, IFD0_OFFSET_POS, first, header.order);
    Ok(Some(state.output))
}

fn rebuild_ifd(ifd: &Ifd, data: &[u8], header: Header, kind: IfdKind, state: &mut RewriteState) -> Result<u32, EngineError>
{
    if kind == IfdKind::Gps
    {
        return Ok(0);
    }
    let mut kept: Vec<Entry> = Vec::new();
    let mut exif_position: Option<usize> = None;
    let mut exif_override: Option<u32> = None;
    for entry in &ifd.entries
    {
        if kind == IfdKind::Primary && entry.tag == TAG_EXIF_IFD
        {
            let rebuilt = rebuild_exif(entry, data, header, state)?;
            match rebuilt
            {
                Some((offset, needs_rewrite)) => {
                    exif_position = Some(kept.len());
                    if needs_rewrite
                    {
                        exif_override = Some(offset);
                    }
                    kept.push(entry.clone());
                }
                None => {
                    state.changed = true;
                }
            }
            continue;
        }
        if kind == IfdKind::Primary && entry.tag == TAG_GPS_IFD && read_entry_long(entry, header.order).and_then(|offset| parse_ifd(data, header, offset).ok()).is_some()
        {
            state.changed = true;
            continue;
        }
        if should_keep_entry(entry.tag, kind, &state.flags)
        {
            kept.push(entry.clone());
        }
        else
        {
            state.changed = true;
        }
    }
    if kind == IfdKind::Exif && kept.len() < ifd.entries.len()
    {
        state.changed = true;
    }
    let primary_rewritten = kind == IfdKind::Primary && kept.len() < ifd.entries.len();
    if !primary_rewritten && exif_override.is_none()
    {
        return Ok(ifd.offset as u32);
    }
    let offset = append_ifd(&mut state.output, &kept, header.order)?;
    if let Some(entry_position) = exif_position
        && let Some(exif_offset) = exif_override
    {
        let raw_pos = offset as usize + 2 + entry_position * ENTRY_BYTES;
        let bytes = encode_u32(exif_offset, header.order);
        state.output[raw_pos + VALUE_FIELD_POS..raw_pos + VALUE_FIELD_POS + VALUE_FIELD_BYTES].copy_from_slice(&bytes);
    }
    Ok(offset)
}

fn rebuild_exif(entry: &Entry, data: &[u8], header: Header, state: &mut RewriteState) -> Result<Option<(u32, bool)>, EngineError>
{
    let Some(exif_offset) = read_entry_long(entry, header.order) else
    {
        return Ok(None);
    };
    let Ok(exif) = parse_ifd(data, header, exif_offset) else
    {
        return Ok(None);
    };
    let mut kept: Vec<Entry> = Vec::new();
    for exif_entry in &exif.entries
    {
        if should_keep_entry(exif_entry.tag, IfdKind::Exif, &state.flags)
        {
            kept.push(exif_entry.clone());
        }
    }
    if kept.is_empty()
    {
        return Ok(None);
    }
    if kept.len() == exif.entries.len()
    {
        return Ok(Some((exif_offset, false)));
    }
    state.changed = true;
    let offset = append_ifd(&mut state.output, &kept, header.order)?;
    Ok(Some((offset, true)))
}

fn should_keep_entry(tag: u16, kind: IfdKind, flags: &SanitizeFlags) -> bool
{
    match kind
    {
        IfdKind::Gps => false,
        IfdKind::Exif => matches!(tag, TAG_EXIF_VERSION | TAG_COMPONENTS_CONFIGURATION | TAG_COMPRESSED_BITS_PER_PIXEL | TAG_FLASHPIX_VERSION | TAG_COLOR_SPACE | TAG_PIXEL_X_DIMENSION | TAG_PIXEL_Y_DIMENSION),
        IfdKind::Primary => {
            if (TAG_XP_START..=TAG_XP_END).contains(&tag)
            {
                return false;
            }
            match tag
            {
                TAG_IMAGE_DESCRIPTION | TAG_MAKE | TAG_MODEL | TAG_SOFTWARE | TAG_DATE_TIME | TAG_ARTIST | TAG_HOST_COMPUTER | TAG_COPYRIGHT | TAG_XML_PACKET | TAG_IPTC | TAG_PHOTOSHOP | TAG_GPS_IFD => false,
                TAG_ICC_PROFILE => flags.color_profile,
                TAG_ORIENTATION => flags.orientation,
                TAG_X_RESOLUTION | TAG_Y_RESOLUTION | TAG_RESOLUTION_UNIT => flags.resolution,
                _ => true,
            }
        }
    }
}

fn collect_ifd(ifd: &Ifd, data: &[u8], header: Header, kind: IfdKind, tags: &mut BTreeMap<String, String>)
{
    let prefix = match kind
    {
        IfdKind::Primary => "TIFF",
        IfdKind::Exif => "EXIF",
        IfdKind::Gps => "GPS",
    };
    for entry in &ifd.entries
    {
        let name = if kind == IfdKind::Gps
        {
            gps_tag_name(entry.tag)
        }
        else
        {
            tag_name(entry.tag)
        };
        let Some(name) = name else
        {
            continue;
        };
        if let Some(value) = read_value(entry, data, header)
            && !value.is_empty()
        {
            tags.insert(format!("{}:{}", prefix, name), value);
        }
    }
}

fn gps_tag_name(tag: u16) -> Option<&'static str>
{
    match tag
    {
        0x0000 => Some("GPSVersionID"),
        0x0001 => Some("GPSLatitudeRef"),
        0x0002 => Some("GPSLatitude"),
        0x0003 => Some("GPSLongitudeRef"),
        0x0004 => Some("GPSLongitude"),
        0x0005 => Some("GPSAltitudeRef"),
        0x0006 => Some("GPSAltitude"),
        0x0007 => Some("GPSTimeStamp"),
        0x0008 => Some("GPSSatellites"),
        0x0009 => Some("GPSStatus"),
        0x000A => Some("GPSMeasureMode"),
        0x000B => Some("GPSDOP"),
        0x000C => Some("GPSSpeedRef"),
        0x000D => Some("GPSSpeed"),
        0x0010 => Some("GPSImgDirectionRef"),
        0x0011 => Some("GPSImgDirection"),
        0x0012 => Some("GPSMapDatum"),
        0x0013 => Some("GPSDestLatitudeRef"),
        0x0014 => Some("GPSDestLatitude"),
        0x0015 => Some("GPSDestLongitudeRef"),
        0x0016 => Some("GPSDestLongitude"),
        0x0017 => Some("GPSDestBearingRef"),
        0x0018 => Some("GPSDestBearing"),
        0x001B => Some("GPSProcessingMethod"),
        0x001C => Some("GPSAreaInformation"),
        0x001D => Some("GPSDateStamp"),
        0x001E => Some("GPSDifferential"),
        _ => None,
    }
}

fn tag_name(tag: u16) -> Option<&'static str>
{
    match tag
    {
        TAG_IMAGE_WIDTH => Some("ImageWidth"),
        TAG_IMAGE_LENGTH => Some("ImageLength"),
        TAG_IMAGE_DESCRIPTION => Some("ImageDescription"),
        TAG_MAKE => Some("Make"),
        TAG_MODEL => Some("Model"),
        TAG_ORIENTATION => Some("Orientation"),
        TAG_X_RESOLUTION => Some("XResolution"),
        TAG_Y_RESOLUTION => Some("YResolution"),
        TAG_RESOLUTION_UNIT => Some("ResolutionUnit"),
        TAG_SOFTWARE => Some("Software"),
        TAG_DATE_TIME => Some("DateTime"),
        TAG_ARTIST => Some("Artist"),
        TAG_HOST_COMPUTER => Some("HostComputer"),
        TAG_COPYRIGHT => Some("Copyright"),
        TAG_XML_PACKET => Some("XMLPacket"),
        TAG_ICC_PROFILE => Some("ICCProfile"),
        TAG_IPTC => Some("IPTC"),
        TAG_PHOTOSHOP => Some("Photoshop"),
        TAG_EXIF_IFD => Some("ExifIFD"),
        TAG_GPS_IFD => Some("GPSInfo"),
        0x0102 => Some("BitsPerSample"),
        0x0103 => Some("Compression"),
        0x0106 => Some("PhotometricInterpretation"),
        0x0111 => Some("StripOffsets"),
        0x0115 => Some("SamplesPerPixel"),
        0x0116 => Some("RowsPerStrip"),
        0x0117 => Some("StripByteCounts"),
        0x011C => Some("PlanarConfiguration"),
        0x013D => Some("Predictor"),
        0x0142 => Some("TileWidth"),
        0x0143 => Some("TileLength"),
        0x0144 => Some("TileOffsets"),
        0x0145 => Some("TileByteCounts"),
        0x0152 => Some("ExtraSamples"),
        0x0153 => Some("SampleFormat"),
        0x829A => Some("ExposureTime"),
        0x829D => Some("FNumber"),
        0x8822 => Some("ExposureProgram"),
        0x8827 => Some("ISOSpeedRatings"),
        0x9000 => Some("ExifVersion"),
        0x9003 => Some("DateTimeOriginal"),
        0x9004 => Some("DateTimeDigitized"),
        0x9101 => Some("ComponentsConfiguration"),
        0x9102 => Some("CompressedBitsPerPixel"),
        0x9201 => Some("ShutterSpeedValue"),
        0x9202 => Some("ApertureValue"),
        0x9204 => Some("ExposureBiasValue"),
        0x9207 => Some("MeteringMode"),
        0x9208 => Some("LightSource"),
        0x9209 => Some("Flash"),
        0x920A => Some("FocalLength"),
        0x927C => Some("MakerNote"),
        0x9286 => Some("UserComment"),
        0xA000 => Some("FlashpixVersion"),
        0xA001 => Some("ColorSpace"),
        0xA002 => Some("PixelXDimension"),
        0xA003 => Some("PixelYDimension"),
        0xA405 => Some("FocalLengthIn35mmFilm"),
        0xA406 => Some("SceneCaptureType"),
        _ => None,
    }
}

fn read_value(entry: &Entry, data: &[u8], header: Header) -> Option<String>
{
    match entry.field_type
    {
        TYPE_ASCII => read_ascii(entry, data, header.order),
        TYPE_SHORT => read_short(entry, data, header.order),
        TYPE_LONG => read_long(entry, data, header.order),
        TYPE_RATIONAL => read_rational(entry, data, header.order),
        _ => None,
    }
}

fn read_ascii(entry: &Entry, data: &[u8], order: ByteOrder) -> Option<String>
{
    let bytes = entry_bytes(entry, data, order, 1)?;
    let text = String::from_utf8_lossy(bytes);
    let trimmed = text.trim_matches(|character: char| character == '\0' || character.is_whitespace()).to_string();
    if trimmed.is_empty()
    {
        return None;
    }
    Some(truncate(&trimmed))
}

fn read_short(entry: &Entry, data: &[u8], order: ByteOrder) -> Option<String>
{
    let bytes = entry_bytes(entry, data, order, TAG_TYPE_SHORT_BYTES)?;
    let mut values = Vec::new();
    for chunk in bytes.as_chunks::<TAG_TYPE_SHORT_BYTES>().0
    {
        let value = match order
        {
            ByteOrder::Little => u16::from_le_bytes([chunk[0], chunk[1]]),
            ByteOrder::Big => u16::from_be_bytes([chunk[0], chunk[1]]),
        };
        values.push(value.to_string());
        if values.len() >= MAX_TEXT_CHARS
        {
            break;
        }
    }
    join_values(values)
}

fn read_long(entry: &Entry, data: &[u8], order: ByteOrder) -> Option<String>
{
    let bytes = entry_bytes(entry, data, order, TAG_TYPE_LONG_BYTES)?;
    let mut values = Vec::new();
    for chunk in bytes.as_chunks::<TAG_TYPE_LONG_BYTES>().0
    {
        let value = match order
        {
            ByteOrder::Little => u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]),
            ByteOrder::Big => u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]),
        };
        values.push(value.to_string());
        if values.len() >= MAX_TEXT_CHARS
        {
            break;
        }
    }
    join_values(values)
}

fn read_rational(entry: &Entry, data: &[u8], order: ByteOrder) -> Option<String>
{
    let bytes = entry_bytes(entry, data, order, RATIONAL_BYTES)?;
    let mut values = Vec::new();
    for chunk in bytes.as_chunks::<RATIONAL_BYTES>().0
    {
        let numerator = match order
        {
            ByteOrder::Little => u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]),
            ByteOrder::Big => u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]),
        };
        let denominator = match order
        {
            ByteOrder::Little => u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]),
            ByteOrder::Big => u32::from_be_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]),
        };
        let whole = numerator.checked_div(denominator).unwrap_or(numerator);
        if denominator != 0 && numerator % denominator == 0
        {
            values.push(whole.to_string());
        }
        else
        {
            values.push(format!("{}/{}", numerator, denominator));
        }
        if values.len() >= MAX_TEXT_CHARS
        {
            break;
        }
    }
    join_values(values)
}

fn join_values(values: Vec<String>) -> Option<String>
{
    if values.is_empty()
    {
        return None;
    }
    Some(truncate(&values.join(", ")))
}

fn entry_bytes<'a>(entry: &'a Entry, data: &'a [u8], order: ByteOrder, unit: usize) -> Option<&'a [u8]>
{
    let total = (entry.count as usize).checked_mul(unit)?;
    if total == 0
    {
        return None;
    }
    if total <= VALUE_FIELD_BYTES
    {
        return entry.raw.get(VALUE_FIELD_POS..VALUE_FIELD_POS + total);
    }
    let offset = read_u32(&entry.raw, VALUE_FIELD_POS, order)? as usize;
    let end = offset.checked_add(total)?;
    if offset >= data.len() || end > data.len()
    {
        return None;
    }
    Some(&data[offset..end])
}

fn truncate(value: &str) -> String
{
    if value.chars().count() > MAX_TEXT_CHARS
    {
        let cut: String = value.chars().take(MAX_TEXT_CHARS).collect();
        format!("{}...", cut)
    }
    else
    {
        value.to_string()
    }
}

fn parse_header(data: &[u8]) -> Result<Header, EngineError>
{
    if data.len() < HEADER_BYTES
    {
        return Err(EngineError::InvalidFormat("tiff header truncated".to_string()));
    }
    let order = if data[..2] == BYTE_ORDER_LE
    {
        ByteOrder::Little
    }
    else if data[..2] == BYTE_ORDER_BE
    {
        ByteOrder::Big
    }
    else
    {
        return Err(EngineError::InvalidFormat("tiff byte order invalid".to_string()));
    };
    let magic = read_u16(data, 2, order).ok_or_else(|| EngineError::InvalidFormat("tiff magic truncated".to_string()))?;
    if magic != TIFF_MAGIC
    {
        return Err(EngineError::InvalidFormat("tiff magic invalid".to_string()));
    }
    let first_ifd = read_u32(data, IFD0_OFFSET_POS, order).ok_or_else(|| EngineError::InvalidFormat("tiff ifd offset truncated".to_string()))?;
    if first_ifd == 0 || (first_ifd as usize) < HEADER_BYTES || (first_ifd as usize) >= data.len()
    {
        return Err(EngineError::InvalidFormat("tiff ifd offset invalid".to_string()));
    }
    Ok(Header { order, first_ifd })
}

fn parse_ifd(data: &[u8], header: Header, offset: u32) -> Result<Ifd, EngineError>
{
    let start = offset as usize;
    if start < HEADER_BYTES || start >= data.len()
    {
        return Err(EngineError::InvalidFormat("tiff ifd offset out of range".to_string()));
    }
    let count = read_u16(data, start, header.order).ok_or_else(|| EngineError::InvalidFormat("tiff ifd truncated".to_string()))? as usize;
    if count > MAX_ENTRIES
    {
        return Err(EngineError::InvalidFormat("tiff ifd entry count unreasonable".to_string()));
    }
    let entries_start = start + 2;
    let entries_bytes = count.checked_mul(ENTRY_BYTES).ok_or_else(|| EngineError::InvalidFormat("tiff ifd size overflow".to_string()))?;
    let entries_end = entries_start.checked_add(entries_bytes).ok_or_else(|| EngineError::InvalidFormat("tiff ifd size overflow".to_string()))?;
    let next_end = entries_end.checked_add(VALUE_FIELD_BYTES).ok_or_else(|| EngineError::InvalidFormat("tiff ifd next overflow".to_string()))?;
    if next_end > data.len()
    {
        return Err(EngineError::InvalidFormat("tiff ifd entries truncated".to_string()));
    }
    let mut entries = Vec::with_capacity(count);
    for index in 0..count
    {
        let entry_start = entries_start + index * ENTRY_BYTES;
        let slice = &data[entry_start..entry_start + ENTRY_BYTES];
        let mut raw = [0u8; ENTRY_BYTES];
        raw.copy_from_slice(slice);
        let tag = read_u16(slice, 0, header.order).unwrap_or(0);
        let field_type = read_u16(slice, 2, header.order).unwrap_or(0);
        let count_value = read_u32(slice, 4, header.order).unwrap_or(0);
        entries.push(Entry { tag, field_type, count: count_value, raw });
    }
    let next = read_u32(data, entries_end, header.order).unwrap_or(0);
    Ok(Ifd { offset: start, entries, next })
}

fn find_long_value(ifd: &Ifd, header: Header, tag: u16) -> Option<u32>
{
    ifd.entries.iter().find(|entry| entry.tag == tag).and_then(|entry| read_entry_long(entry, header.order))
}

fn read_entry_long(entry: &Entry, order: ByteOrder) -> Option<u32>
{
    if entry.count != 1
    {
        return None;
    }
    if entry.field_type == TYPE_SHORT
    {
        return read_u16(&entry.raw[VALUE_FIELD_POS..], 0, order).map(|value| value as u32);
    }
    if entry.field_type == TYPE_LONG
    {
        return read_u32(&entry.raw[VALUE_FIELD_POS..], 0, order);
    }
    None
}

fn append_ifd(output: &mut Vec<u8>, entries: &[Entry], order: ByteOrder) -> Result<u32, EngineError>
{
    if !output.len().is_multiple_of(2)
    {
        output.push(0);
    }
    let offset = output.len();
    if offset > u32::MAX as usize
    {
        return Err(EngineError::InvalidFormat("tiff output too large".to_string()));
    }
    let count = u16::try_from(entries.len()).map_err(|_| EngineError::InvalidFormat("tiff entry count overflow".to_string()))?;
    output.extend_from_slice(&encode_u16(count, order));
    for entry in entries
    {
        output.extend_from_slice(&entry.raw);
    }
    output.extend_from_slice(&encode_u32(0, order));
    Ok(offset as u32)
}

fn wire_chain(output: &mut [u8], header: Header, offsets: &[u32])
{
    for (index, offset) in offsets.iter().enumerate()
    {
        if *offset == 0
        {
            continue;
        }
        let start = *offset as usize;
        let count = read_u16(output, start, header.order).unwrap_or(0) as usize;
        let next_pos = start + 2 + count * ENTRY_BYTES;
        let next = offsets.get(index + 1).copied().unwrap_or(0);
        patch_u32(output, next_pos, next, header.order);
    }
}

fn patch_u32(data: &mut [u8], offset: usize, value: u32, order: ByteOrder)
{
    let end = offset + VALUE_FIELD_BYTES;
    if end > data.len()
    {
        return;
    }
    data[offset..end].copy_from_slice(&encode_u32(value, order));
}

fn encode_u16(value: u16, order: ByteOrder) -> [u8; 2]
{
    match order
    {
        ByteOrder::Little => value.to_le_bytes(),
        ByteOrder::Big => value.to_be_bytes(),
    }
}

fn encode_u32(value: u32, order: ByteOrder) -> [u8; 4]
{
    match order
    {
        ByteOrder::Little => value.to_le_bytes(),
        ByteOrder::Big => value.to_be_bytes(),
    }
}

fn read_u16(data: &[u8], offset: usize, order: ByteOrder) -> Option<u16>
{
    let slice = data.get(offset..offset + 2)?;
    Some(match order
    {
        ByteOrder::Little => u16::from_le_bytes([slice[0], slice[1]]),
        ByteOrder::Big => u16::from_be_bytes([slice[0], slice[1]]),
    })
}

fn read_u32(data: &[u8], offset: usize, order: ByteOrder) -> Option<u32>
{
    let slice = data.get(offset..offset + 4)?;
    Some(match order
    {
        ByteOrder::Little => u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]),
        ByteOrder::Big => u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]),
    })
}

#[cfg(test)]
mod tests
{
    use super::*;

    struct TiffBuilder
    {
        order: ByteOrder,
        data: Vec<u8>,
    }

    impl TiffBuilder
    {
        fn new(order: ByteOrder) -> Self
        {
            let mut data = Vec::new();
            data.extend_from_slice(match order
            {
                ByteOrder::Little => b"II",
                ByteOrder::Big => b"MM",
            });
            data.extend_from_slice(&encode_u16(TIFF_MAGIC, order));
            data.extend_from_slice(&encode_u32(HEADER_BYTES as u32, order));
            Self { order, data }
        }

        fn entry(&self, tag: u16, field_type: u16, count: u32, value: u32) -> Entry
        {
            let mut raw = [0u8; ENTRY_BYTES];
            raw[..2].copy_from_slice(&encode_u16(tag, self.order));
            raw[2..4].copy_from_slice(&encode_u16(field_type, self.order));
            raw[4..8].copy_from_slice(&encode_u32(count, self.order));
            if field_type == TYPE_SHORT
            {
                raw[8..10].copy_from_slice(&encode_u16(value as u16, self.order));
            }
            else
            {
                raw[8..12].copy_from_slice(&encode_u32(value, self.order));
            }
            Entry { tag, field_type, count, raw }
        }

        fn write_ifd(&mut self, entries: &[Entry], next: u32) -> u32
        {
            if !self.data.len().is_multiple_of(2)
            {
                self.data.push(0);
            }
            let offset = self.data.len() as u32;
            self.data.extend_from_slice(&encode_u16(entries.len() as u16, self.order));
            for entry in entries
            {
                self.data.extend_from_slice(&entry.raw);
            }
            self.data.extend_from_slice(&encode_u32(next, self.order));
            offset
        }

        fn reserve_ascii(&mut self, text: &str) -> u32
        {
            let offset = self.data.len() as u32;
            let mut bytes = text.as_bytes().to_vec();
            bytes.push(0);
            self.data.extend_from_slice(&bytes);
            offset
        }
    }

    fn build_sample(order: ByteOrder) -> Vec<u8>
    {
        let mut builder = TiffBuilder::new(order);
        let pixel_offset = builder.data.len() as u32;
        builder.data.extend_from_slice(&[0xAA; 16]);
        let datetime_original = builder.reserve_ascii("2024:01:02 03:04:05");
        let gps_lat_ref = builder.reserve_ascii("North");
        let gps_entries = vec![builder.entry(0x0001, TYPE_ASCII, 6, gps_lat_ref)];
        let gps_offset = builder.write_ifd(&gps_entries, 0);
        let exif_entries = vec![
            builder.entry(0x9003, TYPE_ASCII, 20, datetime_original),
            builder.entry(TAG_COLOR_SPACE, TYPE_SHORT, 1, 1),
            builder.entry(TAG_PIXEL_X_DIMENSION, TYPE_LONG, 1, 4),
            builder.entry(TAG_PIXEL_Y_DIMENSION, TYPE_LONG, 1, 4),
            builder.entry(0x927C, TYPE_LONG, 1, 0x1234),
        ];
        let exif_offset = builder.write_ifd(&exif_entries, 0);
        let x_res_offset = builder.data.len() as u32;
        builder.data.extend_from_slice(&encode_u32(72, order));
        builder.data.extend_from_slice(&encode_u32(1, order));
        let y_res_offset = builder.data.len() as u32;
        builder.data.extend_from_slice(&encode_u32(72, order));
        builder.data.extend_from_slice(&encode_u32(1, order));
        let make_offset = builder.reserve_ascii("Canon");
        let model_offset = builder.reserve_ascii("EOS R5");
        let software_offset = builder.reserve_ascii("CoolTool 1.0");
        let datetime_offset = builder.reserve_ascii("2024:01:02 03:04:05");
        let artist_offset = builder.reserve_ascii("Alice");
        let entries = vec![
            builder.entry(TAG_IMAGE_WIDTH, TYPE_SHORT, 1, 4),
            builder.entry(TAG_IMAGE_LENGTH, TYPE_SHORT, 1, 4),
            builder.entry(0x0102, TYPE_SHORT, 1, 8),
            builder.entry(0x0103, TYPE_SHORT, 1, 1),
            builder.entry(0x0106, TYPE_SHORT, 1, 1),
            builder.entry(0x0111, TYPE_LONG, 1, pixel_offset),
            builder.entry(0x0115, TYPE_SHORT, 1, 1),
            builder.entry(0x0116, TYPE_LONG, 1, 4),
            builder.entry(0x0117, TYPE_LONG, 1, 16),
            builder.entry(TAG_ORIENTATION, TYPE_SHORT, 1, 6),
            builder.entry(TAG_X_RESOLUTION, TYPE_RATIONAL, 1, x_res_offset),
            builder.entry(TAG_Y_RESOLUTION, TYPE_RATIONAL, 1, y_res_offset),
            builder.entry(TAG_RESOLUTION_UNIT, TYPE_SHORT, 1, 2),
            builder.entry(TAG_EXIF_IFD, TYPE_LONG, 1, exif_offset),
            builder.entry(TAG_GPS_IFD, TYPE_LONG, 1, gps_offset),
            builder.entry(TAG_MAKE, TYPE_ASCII, 6, make_offset),
            builder.entry(TAG_MODEL, TYPE_ASCII, 7, model_offset),
            builder.entry(TAG_SOFTWARE, TYPE_ASCII, 13, software_offset),
            builder.entry(TAG_DATE_TIME, TYPE_ASCII, 20, datetime_offset),
            builder.entry(TAG_ARTIST, TYPE_ASCII, 6, artist_offset),
        ];
        let ifd_offset = builder.write_ifd(&entries, 0);
        let mut out = builder.data;
        out[4..8].copy_from_slice(&encode_u32(ifd_offset, order));
        out
    }


    #[test]
    fn tiff_invalid_input_reports_error()
    {
        assert!(inspect_bytes(b"not tiff").is_err());
        assert!(inspect_bytes(b"II*\0").is_err());
        assert!(inspect_bytes(b"MM\0\x2a\xff\xff\xff\xff").is_err());
        assert!(sanitize(b"not tiff", false, false, false).is_err());
    }

    #[test]
    fn sample_tiff_inspects_metadata()
    {
        let data = build_sample(ByteOrder::Little);
        let snapshot = inspect_bytes(&data).expect("inspect");
        assert_eq!(snapshot.tags.get("TIFF:Make").map(String::as_str), Some("Canon"));
        assert_eq!(snapshot.tags.get("TIFF:Model").map(String::as_str), Some("EOS R5"));
        assert_eq!(snapshot.tags.get("TIFF:Software").map(String::as_str), Some("CoolTool 1.0"));
        assert_eq!(snapshot.tags.get("TIFF:DateTime").map(String::as_str), Some("2024:01:02 03:04:05"));
        assert_eq!(snapshot.tags.get("TIFF:Artist").map(String::as_str), Some("Alice"));
        assert_eq!(snapshot.tags.get("TIFF:Orientation").map(String::as_str), Some("6"));
        assert_eq!(snapshot.tags.get("TIFF:ImageWidth").map(String::as_str), Some("4"));
        assert_eq!(snapshot.tags.get("TIFF:ImageLength").map(String::as_str), Some("4"));
        assert_eq!(snapshot.tags.get("TIFF:XResolution").map(String::as_str), Some("72"));
        assert!(snapshot.tags.contains_key("TIFF:ExifIFD"));
        assert!(snapshot.tags.contains_key("TIFF:GPSInfo"));
        assert!(snapshot.tags.contains_key("EXIF:DateTimeOriginal"));
        assert!(snapshot.tags.contains_key("EXIF:ColorSpace"));
        assert!(snapshot.tags.contains_key("EXIF:MakerNote"));
        assert!(snapshot.tags.contains_key("GPS:GPSLatitudeRef"));
    }

    #[test]
    fn sanitize_removes_metadata_and_keeps_structure()
    {
        let data = build_sample(ByteOrder::Little);
        let cleaned = sanitize(&data, false, false, false).expect("sanitize").expect("changed");
        assert!(cleaned.len() >= data.len());
        assert_eq!(&cleaned[..4], &data[..4]);
        let after = inspect_bytes(&cleaned).expect("inspect after");
        assert!(!after.tags.contains_key("TIFF:Make"));
        assert!(!after.tags.contains_key("TIFF:Model"));
        assert!(!after.tags.contains_key("TIFF:Software"));
        assert!(!after.tags.contains_key("TIFF:DateTime"));
        assert!(!after.tags.contains_key("TIFF:Artist"));
        assert!(!after.tags.contains_key("TIFF:Orientation"));
        assert!(!after.tags.contains_key("TIFF:XResolution"));
        assert!(!after.tags.contains_key("TIFF:GPSInfo"));
        assert!(!after.tags.contains_key("EXIF:DateTimeOriginal"));
        assert_eq!(after.tags.get("EXIF:ColorSpace").map(String::as_str), Some("1"));
        assert_eq!(after.tags.get("EXIF:PixelXDimension").map(String::as_str), Some("4"));
        assert_eq!(after.tags.get("TIFF:ImageWidth").map(String::as_str), Some("4"));
        assert_eq!(after.tags.get("TIFF:ImageLength").map(String::as_str), Some("4"));
        assert_eq!(after.tags.get("TIFF:StripByteCounts").map(String::as_str), Some("16"));
        assert!(sanitize(&cleaned, false, false, false).expect("second").is_none());
    }

    #[test]
    fn sanitize_preserves_orientation_and_resolution_when_requested()
    {
        let data = build_sample(ByteOrder::Little);
        let cleaned = sanitize(&data, true, false, true).expect("sanitize").expect("changed");
        let after = inspect_bytes(&cleaned).expect("inspect after");
        assert_eq!(after.tags.get("TIFF:Orientation").map(String::as_str), Some("6"));
        assert!(after.tags.contains_key("TIFF:XResolution"));
        assert!(after.tags.contains_key("TIFF:YResolution"));
        assert!(after.tags.contains_key("TIFF:ResolutionUnit"));
        assert!(!after.tags.contains_key("TIFF:Make"));
        assert!(!after.tags.contains_key("TIFF:GPSInfo"));
    }

    #[test]
    fn sanitize_keeps_exif_color_space_and_dimensions()
    {
        let data = build_sample(ByteOrder::Little);
        let cleaned = sanitize(&data, false, false, false).expect("sanitize").expect("changed");
        let after = inspect_bytes(&cleaned).expect("inspect after");
        assert_eq!(after.tags.get("EXIF:ColorSpace").map(String::as_str), Some("1"));
        assert_eq!(after.tags.get("EXIF:PixelXDimension").map(String::as_str), Some("4"));
        assert_eq!(after.tags.get("EXIF:PixelYDimension").map(String::as_str), Some("4"));
        assert!(!after.tags.contains_key("EXIF:DateTimeOriginal"));
        assert!(!after.tags.contains_key("EXIF:MakerNote"));
    }

    #[test]
    fn sanitize_handles_big_endian()
    {
        let data = build_sample(ByteOrder::Big);
        let snapshot = inspect_bytes(&data).expect("inspect");
        assert_eq!(snapshot.tags.get("TIFF:Make").map(String::as_str), Some("Canon"));
        let cleaned = sanitize(&data, false, false, false).expect("sanitize").expect("changed");
        assert_eq!(&cleaned[..2], b"MM");
        let after = inspect_bytes(&cleaned).expect("inspect after");
        assert!(!after.tags.contains_key("TIFF:Make"));
        assert_eq!(after.tags.get("TIFF:ImageWidth").map(String::as_str), Some("4"));
        assert!(sanitize(&cleaned, false, false, false).expect("second").is_none());
    }

    #[test]
    fn sanitize_returns_none_for_clean_tiff()
    {
        let mut builder = TiffBuilder::new(ByteOrder::Little);
        let entries = vec![builder.entry(TAG_IMAGE_WIDTH, TYPE_SHORT, 1, 4), builder.entry(TAG_IMAGE_LENGTH, TYPE_SHORT, 1, 4)];
        let ifd_offset = builder.write_ifd(&entries, 0);
        let mut out = builder.data;
        out[4..8].copy_from_slice(&encode_u32(ifd_offset, ByteOrder::Little));
        assert!(sanitize(&out, false, false, false).expect("sanitize").is_none());
    }

    #[test]
    fn sanitize_updates_ifd0_pointer_and_keeps_strip_data()
    {
        let data = build_sample(ByteOrder::Little);
        let original_strip_offset = inspect_bytes(&data).expect("inspect").tags.get("TIFF:StripOffsets").cloned();
        let strip_start = original_strip_offset.expect("strip").parse::<usize>().expect("parse");
        let strip_bytes = data[strip_start..strip_start + 16].to_vec();
        let cleaned = sanitize(&data, false, false, false).expect("sanitize").expect("changed");
        assert_eq!(&cleaned[strip_start..strip_start + 16], strip_bytes.as_slice());
        let new_first = u32::from_le_bytes([cleaned[4], cleaned[5], cleaned[6], cleaned[7]]) as usize;
        assert!(new_first >= data.len());
        assert!(inspect_bytes(&cleaned).is_ok());
    }
}
