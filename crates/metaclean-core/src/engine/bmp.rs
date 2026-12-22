use super::EngineError;
use crate::outcome::MetadataSnapshot;
use std::collections::BTreeMap;

const FILE_HEADER_BYTES: usize = 14;
const DIB_SIZE_OFFSET: usize = 14;
const MIN_DIB_SIZE: u32 = 40;
const WIDTH_OFFSET: usize = 18;
const HEIGHT_OFFSET: usize = 22;
const PLANES_OFFSET: usize = 26;
const BIT_COUNT_OFFSET: usize = 28;
const COMPRESSION_OFFSET: usize = 30;
const PIXEL_OFFSET_POS: usize = 10;
const COMPRESSION_NONE: u32 = 0;
const BITS_PER_BYTE: u32 = 8;
const ROW_ALIGN_BITS: u32 = 31;
const ROW_MASK_BITS: u32 = 32;

#[derive(Debug, Clone, Copy)]
struct BmpInfo
{
    width: i32,
    height: i32,
    bit_count: u16,
    compression: u32,
    pixel_offset: usize,
}

pub fn inspect_bytes(data: &[u8]) -> Result<MetadataSnapshot, EngineError>
{
    let info = parse_info(data)?;
    let mut tags = BTreeMap::new();
    tags.insert("BMP:Width".to_string(), info.width.to_string());
    tags.insert("BMP:Height".to_string(), info.height.to_string());
    tags.insert("BMP:BitDepth".to_string(), info.bit_count.to_string());
    Ok(MetadataSnapshot { tags })
}

pub fn sanitize(data: &[u8]) -> Result<Option<Vec<u8>>, EngineError>
{
    let info = parse_info(data)?;
    if info.compression != COMPRESSION_NONE
    {
        return Ok(None);
    }
    let Some(end) = pixel_data_end(&info) else
    {
        return Ok(None);
    };
    if end < info.pixel_offset || end >= data.len()
    {
        return Ok(None);
    }
    Ok(Some(data[..end].to_vec()))
}

fn pixel_data_end(info: &BmpInfo) -> Option<usize>
{
    let bit_count = info.bit_count as u64;
    let width = info.width.unsigned_abs() as u64;
    let height = info.height.unsigned_abs() as u64;
    let row_bits = width.checked_mul(bit_count)?;
    let padded_bits = row_bits.checked_add(ROW_ALIGN_BITS as u64)? & !(ROW_MASK_BITS as u64 - 1);
    let stride = padded_bits / BITS_PER_BYTE as u64;
    let pixels = stride.checked_mul(height)?;
    let offset = info.pixel_offset as u64;
    let total = offset.checked_add(pixels)?;
    if total > usize::MAX as u64
    {
        return None;
    }
    Some(total as usize)
}

fn parse_info(data: &[u8]) -> Result<BmpInfo, EngineError>
{
    if data.len() < FILE_HEADER_BYTES + MIN_DIB_SIZE as usize
    {
        return Err(EngineError::InvalidFormat("bmp header truncated".to_string()));
    }
    if &data[..2] != b"BM"
    {
        return Err(EngineError::InvalidFormat("bmp signature missing".to_string()));
    }
    let dib_size = read_u32_le(data, DIB_SIZE_OFFSET)?;
    if dib_size < MIN_DIB_SIZE
    {
        return Err(EngineError::InvalidFormat("bmp dib header too small".to_string()));
    }
    let required = DIB_SIZE_OFFSET.checked_add(dib_size as usize).ok_or_else(|| EngineError::InvalidFormat("bmp dib size overflow".to_string()))?;
    if required > data.len()
    {
        return Err(EngineError::InvalidFormat("bmp dib header truncated".to_string()));
    }
    let width = read_i32_le(data, WIDTH_OFFSET)?;
    let height = read_i32_le(data, HEIGHT_OFFSET)?;
    if width <= 0 || height == 0
    {
        return Err(EngineError::InvalidFormat("bmp dimensions invalid".to_string()));
    }
    let planes = read_u16_le(data, PLANES_OFFSET)?;
    if planes != 1
    {
        return Err(EngineError::InvalidFormat("bmp plane count invalid".to_string()));
    }
    let bit_count = read_u16_le(data, BIT_COUNT_OFFSET)?;
    if bit_count == 0 || bit_count > 64
    {
        return Err(EngineError::InvalidFormat("bmp bit depth invalid".to_string()));
    }
    let compression = read_u32_le(data, COMPRESSION_OFFSET)?;
    let pixel_offset = read_u32_le(data, PIXEL_OFFSET_POS)? as usize;
    Ok(BmpInfo { width, height, bit_count, compression, pixel_offset })
}

fn read_u16_le(data: &[u8], offset: usize) -> Result<u16, EngineError>
{
    let slice = data.get(offset..offset + 2).ok_or_else(|| EngineError::InvalidFormat("bmp read past end".to_string()))?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32_le(data: &[u8], offset: usize) -> Result<u32, EngineError>
{
    let slice = data.get(offset..offset + 4).ok_or_else(|| EngineError::InvalidFormat("bmp read past end".to_string()))?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_i32_le(data: &[u8], offset: usize) -> Result<i32, EngineError>
{
    let slice = data.get(offset..offset + 4).ok_or_else(|| EngineError::InvalidFormat("bmp read past end".to_string()))?;
    Ok(i32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn build_bmp(width: i32, height: i32, bit_count: u16, extra: &[u8]) -> Vec<u8>
    {
        let dib_size: u32 = 40;
        let pixel_offset = (FILE_HEADER_BYTES + dib_size as usize) as u32;
        let row_bits = (width.unsigned_abs() as u64) * (bit_count as u64);
        let stride = ((row_bits + 31) & !31) / 8;
        let pixel_bytes = stride * (height.unsigned_abs() as u64);
        let file_size = pixel_offset as u64 + pixel_bytes + extra.len() as u64;
        let mut out = Vec::new();
        out.extend_from_slice(b"BM");
        out.extend_from_slice(&(file_size as u32).to_le_bytes());
        out.extend_from_slice(&[0, 0, 0, 0]);
        out.extend_from_slice(&pixel_offset.to_le_bytes());
        out.extend_from_slice(&dib_size.to_le_bytes());
        out.extend_from_slice(&width.to_le_bytes());
        out.extend_from_slice(&height.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&bit_count.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&(pixel_bytes as u32).to_le_bytes());
        out.extend_from_slice(&[0u8; 16]);
        out.extend_from_slice(&vec![0xAAu8; pixel_bytes as usize]);
        out.extend_from_slice(extra);
        out
    }

    #[test]
    fn bmp_inspect_reports_dimensions_and_depth()
    {
        let data = build_bmp(8, -8, 24, &[]);
        let snapshot = inspect_bytes(&data).expect("inspect");
        assert_eq!(snapshot.tags.get("BMP:Width").map(String::as_str), Some("8"));
        assert_eq!(snapshot.tags.get("BMP:Height").map(String::as_str), Some("-8"));
        assert_eq!(snapshot.tags.get("BMP:BitDepth").map(String::as_str), Some("24"));
    }

    #[test]
    fn bmp_trailing_bytes_are_removed()
    {
        let data = build_bmp(8, 8, 24, b"TRAILINGJUNK");
        let cleaned = sanitize(&data).expect("sanitize").expect("changed");
        assert_eq!(cleaned.len() + b"TRAILINGJUNK".len(), data.len());
        assert!(sanitize(&cleaned).expect("sanitize again").is_none());
        assert!(inspect_bytes(&cleaned).is_ok());
    }

    #[test]
    fn bmp_without_trailing_bytes_is_unchanged()
    {
        let data = build_bmp(8, 8, 24, &[]);
        assert!(sanitize(&data).expect("sanitize").is_none());
    }

    #[test]
    fn compressed_bmp_is_not_truncated()
    {
        let mut data = build_bmp(8, 8, 24, b"TRAILINGJUNK");
        data[COMPRESSION_OFFSET..COMPRESSION_OFFSET + 4].copy_from_slice(&1u32.to_le_bytes());
        assert!(sanitize(&data).expect("sanitize").is_none());
    }

    #[test]
    fn invalid_bmp_reports_error()
    {
        assert!(inspect_bytes(b"not bmp").is_err());
        assert!(inspect_bytes(b"BM").is_err());
        let mut data = build_bmp(8, 8, 24, &[]);
        data[0] = b'X';
        assert!(inspect_bytes(&data).is_err());
    }
}
