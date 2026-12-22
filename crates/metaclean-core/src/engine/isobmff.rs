use super::EngineError;
use crate::outcome::MetadataSnapshot;
use std::collections::BTreeMap;

const BOX_HEADER_BYTES: usize = 8;
const LARGE_BOX_HEADER_BYTES: usize = 16;
const TYPE_FIELD_START: usize = 4;
const SIZE_TO_END: u32 = 0;
const SIZE_LARGE: u32 = 1;
const META_FULL_BOX_PREFIX: usize = 4;
const UUID_USER_TYPE_BYTES: usize = 16;
const XMP_UUID: [u8; 16] = [0xBE, 0x7A, 0xCF, 0xCB, 0x97, 0xA9, 0x42, 0xE8, 0x9C, 0x71, 0x99, 0x94, 0x91, 0xE3, 0xAF, 0xAC];
const MAX_DEPTH: usize = 16;
const MAC_EPOCH_OFFSET_SECONDS: i64 = 2_082_844_800;

const TYPE_MOOV: [u8; 4] = *b"moov";
const TYPE_UDTA: [u8; 4] = *b"udta";
const TYPE_UUID: [u8; 4] = *b"uuid";
const TYPE_DATA: [u8; 4] = *b"data";

#[derive(Debug, Clone, Copy)]
struct BoxHeader
{
    start: usize,
    content_start: usize,
    end: usize,
    box_type: [u8; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Func
{
    Moov,
    Trak,
    Mdia,
    Minf,
    Stbl,
    Edts,
    Dinf,
    Meta,
    Iprp,
    Ipco,
    Iinf,
    Ilst,
    Udta,
}

pub fn inspect_bytes(data: &[u8]) -> Result<MetadataSnapshot, EngineError>
{
    let root = parse_children(data, 0, data.len(), 0)?;
    let mut tags = BTreeMap::new();
    if let Some(ftyp) = root.iter().find(|header| &header.box_type == b"ftyp")
        && let Some(brand) = data.get(ftyp.content_start..ftyp.content_start + 4)
    {
        let label = String::from_utf8_lossy(brand).trim().to_string();
        if !label.is_empty()
        {
            tags.insert("ISOBMFF:Brand".to_string(), label);
        }
    }
    walk(&root, data, &mut tags, 0);
    Ok(MetadataSnapshot { tags })
}

pub fn sanitize(data: &[u8]) -> Result<Option<Vec<u8>>, EngineError>
{
    let root = parse_children(data, 0, data.len(), 0)?;
    let mut changed = false;
    let mut output = Vec::with_capacity(data.len());
    let mut cursor = 0usize;
    for header in &root
    {
        if header.start > cursor
        {
            output.extend_from_slice(&data[cursor..header.start]);
        }
        if is_xmp_uuid(header, data)
        {
            changed = true;
            cursor = header.end;
            continue;
        }
        if header.box_type == TYPE_UDTA
        {
            changed = true;
            cursor = header.end;
            continue;
        }
        if header.box_type == *b"meta"
        {
            let inner_start = inner_start_for(header, data);
            if inner_start <= header.end
            {
                let children = parse_children(data, inner_start, header.end, 1)?;
                if let Some(rebuilt) = rebuild_meta_box(header, &children, data, inner_start, 1)?
                {
                    changed = true;
                    output.extend_from_slice(&rebuilt);
                    cursor = header.end;
                    continue;
                }
            }
        }
        if header.box_type == TYPE_MOOV
        {
            let children = parse_children(data, header.content_start, header.end, 1)?;
            if let Some(content) = rebuild_children(&children, data, header.content_start, header.end, 1, Func::Moov)?
            {
                changed = true;
                output.extend_from_slice(&encode_box(&TYPE_MOOV, &content));
                cursor = header.end;
                continue;
            }
        }
        output.extend_from_slice(&data[header.start..header.end]);
        cursor = header.end;
    }
    if cursor < data.len()
    {
        output.extend_from_slice(&data[cursor..]);
    }
    if !changed
    {
        return Ok(None);
    }
    Ok(Some(output))
}

fn is_xmp_uuid(header: &BoxHeader, data: &[u8]) -> bool
{
    if header.box_type != TYPE_UUID
    {
        return false;
    }
    let content = &data[header.content_start..header.end];
    content.len() >= UUID_USER_TYPE_BYTES && content[..UUID_USER_TYPE_BYTES] == XMP_UUID
}

fn func_for(box_type: &[u8; 4]) -> Option<Func>
{
    match box_type
    {
        b"moov" => Some(Func::Moov),
        b"trak" => Some(Func::Trak),
        b"mdia" => Some(Func::Mdia),
        b"minf" => Some(Func::Minf),
        b"stbl" => Some(Func::Stbl),
        b"edts" => Some(Func::Edts),
        b"dinf" => Some(Func::Dinf),
        b"meta" => Some(Func::Meta),
        b"iprp" => Some(Func::Iprp),
        b"ipco" => Some(Func::Ipco),
        b"iinf" => Some(Func::Iinf),
        b"ilst" => Some(Func::Ilst),
        b"udta" => Some(Func::Udta),
        _ => None,
    }
}

fn inner_start_for(header: &BoxHeader, data: &[u8]) -> usize
{
    if &header.box_type != b"meta"
    {
        return header.content_start;
    }
    let prefix = data.get(header.content_start..header.content_start + 4);
    let looks_like_size = prefix.map(|bytes| u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])).unwrap_or(0);
    if looks_like_size == 0
    {
        header.content_start + META_FULL_BOX_PREFIX
    }
    else
    {
        header.content_start
    }
}

fn rebuild_children(children: &[BoxHeader], data: &[u8], content_start: usize, content_end: usize, depth: usize, context: Func) -> Result<Option<Vec<u8>>, EngineError>
{
    if depth > MAX_DEPTH
    {
        return Err(EngineError::InvalidFormat("isobmff nesting too deep".to_string()));
    }
    let mut changed = false;
    let mut output = Vec::new();
    let mut cursor = content_start;
    for header in children
    {
        if header.start > cursor
        {
            output.extend_from_slice(&data[cursor..header.start]);
        }
        if should_strip(header, context)
        {
            changed = true;
            cursor = header.end;
            continue;
        }
        if let Some(cleared) = zero_timestamps(header, data)
        {
            changed = true;
            output.extend_from_slice(&cleared);
            cursor = header.end;
            continue;
        }
        if let Some(child_context) = func_for(&header.box_type)
        {
            let inner_start = inner_start_for(header, data);
            if inner_start <= header.end
            {
                let inner = parse_children(data, inner_start, header.end, depth + 1)?;
                if let Some(inner_content) = rebuild_children(&inner, data, inner_start, header.end, depth + 1, child_context)?
                {
                    let mut body = Vec::with_capacity(inner_start - header.content_start + inner_content.len());
                    body.extend_from_slice(&data[header.content_start..inner_start]);
                    body.extend_from_slice(&inner_content);
                    changed = true;
                    output.extend_from_slice(&encode_box(&header.box_type, &body));
                    cursor = header.end;
                    continue;
                }
            }
        }
        output.extend_from_slice(&data[header.start..header.end]);
        cursor = header.end;
    }
    if cursor < content_end
    {
        output.extend_from_slice(&data[cursor..content_end]);
    }
    if changed
    {
        Ok(Some(output))
    }
    else
    {
        Ok(None)
    }
}

fn should_strip(header: &BoxHeader, context: Func) -> bool
{
    match &header.box_type
    {
        b"udta" => true,
        b"ilst" | b"keys" => context == Func::Meta,
        b"XMP_" => true,
        _ => false,
    }
}

#[derive(Debug, Clone)]
struct HeifItem
{
    id: u32,
    item_type: String,
    content_type: Option<String>,
    offset: u64,
    length: u64,
}

fn is_metadata_item(item: &HeifItem) -> bool
{
    if item.item_type == "Exif"
    {
        return true;
    }
    if item.item_type == "mime"
        && let Some(content_type) = &item.content_type
    {
        let lowered = content_type.to_ascii_lowercase();
        return lowered.contains("rdf+xml") || lowered.contains("xmp") || lowered.contains("xml");
    }
    false
}

fn collect_heif_items(children: &[BoxHeader], data: &[u8]) -> Vec<HeifItem>
{
    let mut types: BTreeMap<u32, (String, Option<String>)> = BTreeMap::new();
    if let Some(iinf) = children.iter().find(|header| &header.box_type == b"iinf")
    {
        let content = &data[iinf.content_start..iinf.end];
        if content.len() >= 6
        {
            let version = content[0];
            let count_size = if version == 0 { 2 } else { 4 };
            let cursor = 4 + count_size;
            let boxes = parse_children(data, iinf.content_start + cursor, iinf.end, 0).unwrap_or_default();
            for entry in boxes
            {
                if &entry.box_type != b"infe"
                {
                    continue;
                }
                let body = &data[entry.content_start..entry.end];
                if body.len() < 4
                {
                    continue;
                }
                let infe_version = body[0];
                let (id_size, type_start) = if infe_version >= 3 { (4usize, 4 + 4 + 2) } else { (2usize, 4 + 2 + 2) };
                if body.len() < type_start + 4
                {
                    continue;
                }
                let id = if id_size == 4 { u32::from_be_bytes([body[4], body[5], body[6], body[7]]) } else { u16::from_be_bytes([body[4], body[5]]) as u32 };
                let item_type = String::from_utf8_lossy(&body[type_start..type_start + 4]).to_string();
                let after_type = type_start + 4;
                let mut content_type = None;
                if item_type == "mime" && after_type < body.len()
                {
                    let name_end = body[after_type..].iter().position(|byte| *byte == 0).map(|index| after_type + index + 1).unwrap_or(body.len());
                    if name_end < body.len()
                    {
                        let ct_end = body[name_end..].iter().position(|byte| *byte == 0).map(|index| name_end + index).unwrap_or(body.len());
                        content_type = Some(String::from_utf8_lossy(&body[name_end..ct_end]).to_string());
                    }
                }
                types.insert(id, (item_type, content_type));
            }
        }
    }
    let mut items = Vec::new();
    if let Some(iloc) = children.iter().find(|header| &header.box_type == b"iloc")
    {
        let content = &data[iloc.content_start..iloc.end];
        if content.len() >= 8
        {
            let version = content[0];
            let sizes = content[4];
            let offset_size = (sizes >> 4) as usize;
            let length_size = (sizes & 0x0F) as usize;
            let base_offset_size = (content[5] >> 4) as usize;
            let index_size = if version == 1 || version == 2 { (content[5] & 0x0F) as usize } else { 0 };
            let mut cursor = 6usize;
            let (count, count_size) = if version < 2
            {
                if content.len() < cursor + 2
                {
                    return items;
                }
                let value = u16::from_be_bytes([content[cursor], content[cursor + 1]]) as usize;
                (value, 2usize)
            }
            else
            {
                if content.len() < cursor + 4
                {
                    return items;
                }
                let value = u32::from_be_bytes([content[cursor], content[cursor + 1], content[cursor + 2], content[cursor + 3]]) as usize;
                (value, 4usize)
            };
            cursor += count_size;
            for _ in 0..count
            {
                let id = if version < 2
                {
                    if content.len() < cursor + 2
                    {
                        break;
                    }
                    let value = u16::from_be_bytes([content[cursor], content[cursor + 1]]) as u32;
                    cursor += 2;
                    value
                }
                else
                {
                    if content.len() < cursor + 4
                    {
                        break;
                    }
                    let value = u32::from_be_bytes([content[cursor], content[cursor + 1], content[cursor + 2], content[cursor + 3]]);
                    cursor += 4;
                    value
                };
                if version == 1 || version == 2
                {
                    cursor += 2;
                }
                cursor += 2;
                let base_offset = read_uint(content, cursor, base_offset_size).unwrap_or(0);
                cursor += base_offset_size;
                if content.len() < cursor + 2
                {
                    break;
                }
                let extent_count = u16::from_be_bytes([content[cursor], content[cursor + 1]]) as usize;
                cursor += 2;
                let mut extent_offset = 0u64;
                let mut extent_length = 0u64;
                for _ in 0..extent_count
                {
                    cursor += index_size;
                    extent_offset = read_uint(content, cursor, offset_size).unwrap_or(0);
                    cursor += offset_size;
                    extent_length = read_uint(content, cursor, length_size).unwrap_or(0);
                    cursor += length_size;
                }
                let (item_type, content_type) = types.get(&id).cloned().unwrap_or_else(|| (String::from("unknown"), None));
                items.push(HeifItem { id, item_type, content_type, offset: base_offset + extent_offset, length: extent_length });
            }
        }
    }
    items
}

fn read_uint(content: &[u8], cursor: usize, size: usize) -> Option<u64>
{
    if size == 0 || size > 8 || cursor + size > content.len()
    {
        return None;
    }
    let mut value = 0u64;
    for index in 0..size
    {
        value = (value << 8) | content[cursor + index] as u64;
    }
    Some(value)
}

fn rebuild_meta_box(header: &BoxHeader, children: &[BoxHeader], data: &[u8], inner_start: usize, depth: usize) -> Result<Option<Vec<u8>>, EngineError>
{
    let prefix = &data[header.content_start..inner_start];
    let items = collect_heif_items(children, data);
    let metadata_ids: Vec<u32> = items.iter().filter(|item| is_metadata_item(item)).map(|item| item.id).collect();
    if metadata_ids.is_empty()
    {
        return Ok(None);
    }
    let mut changed = false;
    let mut output = Vec::new();
    let mut cursor = inner_start;
    for child in children
    {
        if child.start > cursor
        {
            output.extend_from_slice(&data[cursor..child.start]);
        }
        let rebuilt = if child.box_type == *b"iinf"
        {
            rebuild_iinf(child, data, &metadata_ids)
        }
        else if child.box_type == *b"iloc"
        {
            rebuild_iloc(child, data, &metadata_ids)
        }
        else if child.box_type == *b"iref"
        {
            rebuild_iref(child, data, &metadata_ids)
        }
        else
        {
            None
        };
        if let Some(rebuilt) = rebuilt
        {
            changed = true;
            output.extend_from_slice(&rebuilt);
            cursor = child.end;
            continue;
        }
        if &child.box_type == b"udta"
        {
            changed = true;
            cursor = child.end;
            continue;
        }
        output.extend_from_slice(&data[child.start..child.end]);
        cursor = child.end;
    }
    if cursor < header.end
    {
        output.extend_from_slice(&data[cursor..header.end]);
    }
    let _ = depth;
    if !changed
    {
        return Ok(None);
    }
    let mut body = Vec::with_capacity(prefix.len() + output.len());
    body.extend_from_slice(prefix);
    body.extend_from_slice(&output);
    Ok(Some(encode_box(b"meta", &body)))
}

fn rebuild_iinf(header: &BoxHeader, data: &[u8], metadata_ids: &[u32]) -> Option<Vec<u8>>
{
    let content = &data[header.content_start..header.end];
    if content.len() < 6
    {
        return None;
    }
    let version = content[0];
    let count_size = if version == 0 { 2usize } else { 4usize };
    let count_offset = 4usize;
    let entries_start = count_offset + count_size;
    let entries = parse_children(data, header.content_start + entries_start, header.end, 0).ok()?;
    let mut kept = Vec::new();
    let mut removed = false;
    for entry in entries
    {
        if &entry.box_type == b"infe"
        {
            let body = &data[entry.content_start..entry.end];
            let infe_version = body.first().copied().unwrap_or(0);
            let id = if infe_version >= 3
            {
                if body.len() < 8
                {
                    0
                }
                else
                {
                    u32::from_be_bytes([body[4], body[5], body[6], body[7]])
                }
            }
            else if body.len() >= 6
            {
                u16::from_be_bytes([body[4], body[5]]) as u32
            }
            else
            {
                0
            };
            if metadata_ids.contains(&id)
            {
                removed = true;
                continue;
            }
        }
        kept.push(data[entry.start..entry.end].to_vec());
    }
    if !removed
    {
        return None;
    }
    let mut body = Vec::new();
    body.extend_from_slice(&content[..count_offset]);
    let count = kept.len();
    if count_size == 2
    {
        body.extend_from_slice(&(count as u16).to_be_bytes());
    }
    else
    {
        body.extend_from_slice(&(count as u32).to_be_bytes());
    }
    for entry in kept
    {
        body.extend_from_slice(&entry);
    }
    Some(encode_box(b"iinf", &body))
}

fn rebuild_iloc(header: &BoxHeader, data: &[u8], metadata_ids: &[u32]) -> Option<Vec<u8>>
{
    let content = &data[header.content_start..header.end];
    if content.len() < 8
    {
        return None;
    }
    let version = content[0];
    let sizes = content[4];
    let offset_size = (sizes >> 4) as usize;
    let length_size = (sizes & 0x0F) as usize;
    let base_offset_size = (content[5] >> 4) as usize;
    let index_size = if version == 1 || version == 2 { (content[5] & 0x0F) as usize } else { 0 };
    let count_size = if version < 2 { 2usize } else { 4usize };
    let count_offset = 6usize;
    let (count, mut cursor) = if version < 2
    {
        if content.len() < count_offset + 2
        {
            return None;
        }
        (u16::from_be_bytes([content[count_offset], content[count_offset + 1]]) as usize, count_offset + 2)
    }
    else
    {
        if content.len() < count_offset + 4
        {
            return None;
        }
        (u32::from_be_bytes([content[count_offset], content[count_offset + 1], content[count_offset + 2], content[count_offset + 3]]) as usize, count_offset + 4)
    };
    let header_prefix = content[..count_offset].to_vec();
    let mut kept_entries = Vec::new();
    let mut removed = false;
    for _ in 0..count
    {
        let entry_start = cursor;
        let id = if version < 2
        {
            if content.len() < cursor + 2
            {
                return None;
            }
            let value = u16::from_be_bytes([content[cursor], content[cursor + 1]]) as u32;
            cursor += 2;
            value
        }
        else
        {
            if content.len() < cursor + 4
            {
                return None;
            }
            let value = u32::from_be_bytes([content[cursor], content[cursor + 1], content[cursor + 2], content[cursor + 3]]);
            cursor += 4;
            value
        };
        if version == 1 || version == 2
        {
            cursor += 2;
        }
        cursor += 2;
        cursor += base_offset_size;
        if content.len() < cursor + 2
        {
            return None;
        }
        let extent_count = u16::from_be_bytes([content[cursor], content[cursor + 1]]) as usize;
        cursor += 2;
        for _ in 0..extent_count
        {
            cursor += index_size + offset_size + length_size;
        }
        if cursor > content.len()
        {
            return None;
        }
        if metadata_ids.contains(&id)
        {
            removed = true;
        }
        else
        {
            kept_entries.push(content[entry_start..cursor].to_vec());
        }
    }
    if !removed
    {
        return None;
    }
    let mut body = header_prefix;
    let kept_count = kept_entries.len();
    if count_size == 2
    {
        body.extend_from_slice(&(kept_count as u16).to_be_bytes());
    }
    else
    {
        body.extend_from_slice(&(kept_count as u32).to_be_bytes());
    }
    for entry in kept_entries
    {
        body.extend_from_slice(&entry);
    }
    Some(encode_box(b"iloc", &body))
}

fn rebuild_iref(header: &BoxHeader, data: &[u8], metadata_ids: &[u32]) -> Option<Vec<u8>>
{
    let content = &data[header.content_start..header.end];
    if content.len() < 8
    {
        return None;
    }
    let version = content[0];
    let id_size = if version == 0 { 2usize } else { 4usize };
    let entries = parse_children(data, header.content_start + 4, header.end, 0).ok()?;
    let mut kept_entries = Vec::new();
    let mut removed = false;
    for entry in entries
    {
        let body = &data[entry.content_start..entry.end];
        let mut involves = false;
        if body.len() >= 4 + id_size + 2
        {
            let from_id = if id_size == 2 { u16::from_be_bytes([body[4], body[5]]) as u32 } else { u32::from_be_bytes([body[4], body[5], body[6], body[7]]) };
            let count_offset = 4 + id_size;
            let ref_count = u16::from_be_bytes([body[count_offset], body[count_offset + 1]]) as usize;
            let mut pos = count_offset + 2;
            involves = metadata_ids.contains(&from_id);
            for _ in 0..ref_count
            {
                if pos + id_size > body.len()
                {
                    break;
                }
                let to_id = if id_size == 2 { u16::from_be_bytes([body[pos], body[pos + 1]]) as u32 } else { u32::from_be_bytes([body[pos], body[pos + 1], body[pos + 2], body[pos + 3]]) };
                if metadata_ids.contains(&to_id)
                {
                    involves = true;
                }
                pos += id_size;
            }
        }
        if involves
        {
            removed = true;
        }
        else
        {
            kept_entries.push(data[entry.start..entry.end].to_vec());
        }
    }
    if !removed
    {
        return None;
    }
    let mut body = content[..4].to_vec();
    for entry in kept_entries
    {
        body.extend_from_slice(&entry);
    }
    Some(encode_box(b"iref", &body))
}

fn zero_timestamps(header: &BoxHeader, data: &[u8]) -> Option<Vec<u8>>
{
    if !matches!(&header.box_type, b"mvhd" | b"tkhd" | b"mdhd")
    {
        return None;
    }
    let content = &data[header.content_start..header.end];
    if content.len() < 8
    {
        return None;
    }
    let version = content[0];
    let (first, second) = if version == 1 { ((4usize, 12usize), (12usize, 20usize)) } else { ((4usize, 8usize), (8usize, 12usize)) };
    if content.len() < second.1
    {
        return None;
    }
    let any_nonzero = content[first.0..first.1].iter().any(|byte| *byte != 0) || content[second.0..second.1].iter().any(|byte| *byte != 0);
    if !any_nonzero
    {
        return None;
    }
    let mut cleared = content.to_vec();
    for byte in &mut cleared[first.0..first.1]
    {
        *byte = 0;
    }
    for byte in &mut cleared[second.0..second.1]
    {
        *byte = 0;
    }
    Some(encode_box(&header.box_type, &cleared))
}

fn walk(boxes: &[BoxHeader], data: &[u8], tags: &mut BTreeMap<String, String>, depth: usize)
{
    if depth > MAX_DEPTH
    {
        return;
    }
    for header in boxes
    {
        let content = &data[header.content_start.min(data.len())..header.end.min(data.len())];
        match &header.box_type
        {
            b"uuid" => collect_uuid(header, content, tags),
            b"mvhd" => {
                if let Some(created) = read_creation_time(content)
                {
                    tags.insert("ISOBMFF:CreationTime".to_string(), created);
                }
            }
            b"tkhd" => {
                if let Some(created) = read_creation_time(content)
                {
                    tags.insert("ISOBMFF:TrackCreationTime".to_string(), created);
                }
            }
            b"mdhd" => {
                if let Some(created) = read_creation_time(content)
                {
                    tags.insert("ISOBMFF:MediaCreationTime".to_string(), created);
                }
            }
            b"XMP_" => collect_xmp(&String::from_utf8_lossy(content), tags),
            _ => {}
        }
        if let Some(child_context) = func_for(&header.box_type)
        {
            let inner_start = inner_start_for(header, data);
            if inner_start <= header.end
                && let Ok(inner) = parse_children(data, inner_start, header.end, depth + 1)
            {
                if child_context == Func::Ilst
                {
                    collect_ilst(&inner, data, tags);
                }
                else if child_context == Func::Udta
                {
                    collect_quicktime_names(&inner, data, tags);
                }
                else if child_context == Func::Meta
                {
                    collect_heif_metadata(&inner, data, tags);
                }
                walk(&inner, data, tags, depth + 1);
            }
        }
    }
}

fn collect_heif_metadata(children: &[BoxHeader], data: &[u8], tags: &mut BTreeMap<String, String>)
{
    for item in collect_heif_items(children, data)
    {
        if !is_metadata_item(&item)
        {
            continue;
        }
        let start = item.offset as usize;
        let end = start.saturating_add(item.length as usize);
        if end > data.len() || start >= end
        {
            continue;
        }
        let payload = &data[start..end];
        if item.item_type == "Exif"
        {
            let tiff_start = if payload.len() >= 10 && &payload[4..10] == b"Exif\0\0"
            {
                10
            }
            else if payload.len() >= 4
            {
                let skip = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]) as usize;
                (4 + skip).min(payload.len())
            }
            else
            {
                continue;
            };
            let exif_bytes = payload[tiff_start..].to_vec();
            if let Ok(parsed) = exif::Reader::new().read_raw(exif_bytes)
            {
                for field in parsed.fields()
                {
                    let value = super::exif_field_value(&parsed, field);
                    tags.insert(format!("EXIF:{}", field.tag), value);
                }
            }
        }
        else if item.item_type == "mime"
        {
            collect_xmp(&String::from_utf8_lossy(payload), tags);
        }
    }
}

fn collect_uuid(header: &BoxHeader, content: &[u8], tags: &mut BTreeMap<String, String>)
{
    if content.len() < UUID_USER_TYPE_BYTES
    {
        return;
    }
    let payload = &content[UUID_USER_TYPE_BYTES..];
    if content[..UUID_USER_TYPE_BYTES] == XMP_UUID || payload.starts_with(b"<?xpacket") || payload.windows(12).any(|window| window == b"<x:xmpmeta>")
    {
        collect_xmp(&String::from_utf8_lossy(payload), tags);
    }
    let _ = header;
}

fn decode_type_name(box_type: &[u8; 4]) -> String
{
    let mut out = String::new();
    for byte in box_type
    {
        if *byte == 0xA9
        {
            out.push('\u{a9}');
        }
        else
        {
            out.push(*byte as char);
        }
    }
    out
}

fn is_printable_name(name: &str) -> bool
{
    name.chars().all(|character| character == '\u{a9}' || character.is_ascii_graphic() || character == ' ')
}

fn collect_quicktime_names(boxes: &[BoxHeader], data: &[u8], tags: &mut BTreeMap<String, String>)
{
    for header in boxes
    {
        let name = decode_type_name(&header.box_type);
        if !name.starts_with('\u{a9}') || !is_printable_name(&name)
        {
            continue;
        }
        let content = &data[header.content_start.min(data.len())..header.end.min(data.len())];
        if content.len() < 4
        {
            continue;
        }
        let declared = u16::from_be_bytes([content[0], content[1]]) as usize;
        let available = content.len() - 4;
        let take = declared.min(available);
        let text = String::from_utf8_lossy(&content[4..4 + take]).trim_matches('\0').trim().to_string();
        if !text.is_empty()
        {
            tags.insert(format!("QuickTime:{}", name.trim_start_matches('\u{a9}')), text);
        }
    }
}

fn collect_ilst(boxes: &[BoxHeader], data: &[u8], tags: &mut BTreeMap<String, String>)
{
    for header in boxes
    {
        let name = decode_type_name(&header.box_type);
        if !is_printable_name(&name)
        {
            continue;
        }
        let Ok(inner) = parse_children(data, header.content_start, header.end, 0) else
        {
            continue;
        };
        for data_box in &inner
        {
            if data_box.box_type != TYPE_DATA
            {
                continue;
            }
            let content = &data[data_box.content_start.min(data.len())..data_box.end.min(data.len())];
            if content.len() <= 8
            {
                continue;
            }
            let data_type = u32::from_be_bytes([content[0], content[1], content[2], content[3]]) & 0x00FF_FFFF;
            if data_type != 1 && data_type != 2 && data_type != 3
            {
                let key = name.trim_start_matches('\u{a9}').to_string();
                tags.insert(format!("QuickTime:{}", key), format!("{} bytes", content.len() - 8));
                continue;
            }
            let text = String::from_utf8_lossy(&content[8..]).trim_matches('\0').trim().to_string();
            if text.is_empty()
            {
                continue;
            }
            let key = name.trim_start_matches('\u{a9}').to_string();
            tags.insert(format!("QuickTime:{}", key), text);
        }
    }
}

fn read_creation_time(content: &[u8]) -> Option<String>
{
    if content.len() < 8
    {
        return None;
    }
    let version = content[0];
    if version == 1
    {
        if content.len() < 12
        {
            return None;
        }
        let seconds = u64::from_be_bytes([content[4], content[5], content[6], content[7], content[8], content[9], content[10], content[11]]);
        return format_mac_time(seconds as i64);
    }
    let seconds = u32::from_be_bytes([content[4], content[5], content[6], content[7]]) as i64;
    format_mac_time(seconds)
}

fn format_mac_time(seconds: i64) -> Option<String>
{
    if seconds <= 0
    {
        return None;
    }
    let unix = seconds - MAC_EPOCH_OFFSET_SECONDS;
    let days = unix.div_euclid(86_400);
    let remainder = unix.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = remainder / 3_600;
    let minute = (remainder % 3_600) / 60;
    let second = remainder % 60;
    Some(format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02} UTC", year, month, day, hour, minute, second))
}

fn civil_from_days(days: i64) -> (i64, u32, u32)
{
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = if month <= 2 { year + 1 } else { year };
    (year, month, day)
}

fn collect_xmp(xml: &str, tags: &mut BTreeMap<String, String>)
{
    let extracted = super::xmp::extract_leaf_elements(xml);
    if extracted.is_empty()
    {
        tags.insert("XMP:Packet".to_string(), format!("{} bytes", xml.len()));
    }
    for (name, value) in extracted
    {
        tags.insert(format!("XMP:{}", name), value);
    }
}

fn parse_children(data: &[u8], start: usize, end: usize, depth: usize) -> Result<Vec<BoxHeader>, EngineError>
{
    if depth > MAX_DEPTH
    {
        return Err(EngineError::InvalidFormat("isobmff nesting too deep".to_string()));
    }
    let mut boxes = Vec::new();
    let mut cursor = start;
    while cursor + BOX_HEADER_BYTES <= end
    {
        let size = u32::from_be_bytes([data[cursor], data[cursor + 1], data[cursor + 2], data[cursor + 3]]);
        let box_type = [data[cursor + TYPE_FIELD_START], data[cursor + TYPE_FIELD_START + 1], data[cursor + TYPE_FIELD_START + 2], data[cursor + TYPE_FIELD_START + 3]];
        let (total, header) = match size
        {
            SIZE_TO_END => ((end - cursor) as u64, BOX_HEADER_BYTES),
            SIZE_LARGE => {
                if cursor + LARGE_BOX_HEADER_BYTES > end
                {
                    return Err(EngineError::InvalidFormat("isobmff large box header truncated".to_string()));
                }
                let big = u64::from_be_bytes([data[cursor + 8], data[cursor + 9], data[cursor + 10], data[cursor + 11], data[cursor + 12], data[cursor + 13], data[cursor + 14], data[cursor + 15]]);
                (big, LARGE_BOX_HEADER_BYTES)
            }
            other => (other as u64, BOX_HEADER_BYTES),
        };
        if total < header as u64
        {
            return Err(EngineError::InvalidFormat("isobmff box smaller than header".to_string()));
        }
        let box_end = cursor.checked_add(total as usize).ok_or_else(|| EngineError::InvalidFormat("isobmff box overflow".to_string()))?;
        if box_end > end
        {
            return Err(EngineError::InvalidFormat("isobmff box past end".to_string()));
        }
        boxes.push(BoxHeader { start: cursor, content_start: cursor + header, end: box_end, box_type });
        cursor = box_end;
    }
    Ok(boxes)
}

fn encode_box(box_type: &[u8; 4], content: &[u8]) -> Vec<u8>
{
    let total = BOX_HEADER_BYTES + content.len();
    let mut out = Vec::with_capacity(total);
    if total <= u32::MAX as usize
    {
        out.extend_from_slice(&(total as u32).to_be_bytes());
        out.extend_from_slice(box_type);
    }
    else
    {
        out.extend_from_slice(&SIZE_LARGE.to_be_bytes());
        out.extend_from_slice(box_type);
        out.extend_from_slice(&(total as u64).to_be_bytes());
    }
    out.extend_from_slice(content);
    out
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn ilst_named(name: &[u8; 4], value: &[u8]) -> Vec<u8>
    {
        let mut data_content = vec![0u8; 8];
        data_content[3] = 1;
        data_content.extend_from_slice(value);
        encode_box(name, &encode_box(b"data", &data_content))
    }

    fn moov_with_udta_and_meta() -> Vec<u8>
    {
        let mut meta_content = vec![0u8; 4];
        meta_content.extend_from_slice(&encode_box(b"hdlr", &[0u8; 24]));
        meta_content.extend_from_slice(&encode_box(b"ilst", &ilst_named(b"\xa9ART", b"Bob")));
        let udta = encode_box(b"udta", &encode_box(b"meta", &meta_content));
        let mut mvhd_content = vec![0u8; 100];
        mvhd_content[4..8].copy_from_slice(&3_700_000_000u32.to_be_bytes());
        let mvhd = encode_box(b"mvhd", &mvhd_content);
        encode_box(b"moov", &[mvhd, udta].concat())
    }

    fn ftyp_and_mdat(moov: &[u8]) -> Vec<u8>
    {
        let ftyp = encode_box(b"ftyp", b"isom\0\0\0\0isommp41");
        let mdat = encode_box(b"mdat", &[1, 2, 3, 4, 5]);
        [ftyp, moov.to_vec(), mdat].concat()
    }

    #[test]
    fn clean_isobmff_is_unchanged()
    {
        let ftyp = encode_box(b"ftyp", b"isom\0\0\0\0isommp41");
        let mdat = encode_box(b"mdat", &[1, 2, 3]);
        let data = [ftyp, mdat].concat();
        let snapshot = inspect_bytes(&data).expect("inspect");
        assert_eq!(snapshot.tags.get("ISOBMFF:Brand").map(String::as_str), Some("isom"));
        assert!(sanitize(&data).expect("sanitize").is_none());
    }

    #[test]
    fn udta_and_meta_ilst_are_removed()
    {
        let data = ftyp_and_mdat(&moov_with_udta_and_meta());
        let snapshot = inspect_bytes(&data).expect("inspect");
        assert_eq!(snapshot.tags.get("QuickTime:ART").map(String::as_str), Some("Bob"));
        assert!(snapshot.tags.contains_key("ISOBMFF:CreationTime"));
        let cleaned = sanitize(&data).expect("sanitize").expect("changed");
        let after = inspect_bytes(&cleaned).expect("inspect after");
        assert!(!after.tags.contains_key("QuickTime:ART"));
        assert!(!after.tags.contains_key("ISOBMFF:CreationTime"));
        assert!(after.tags.contains_key("ISOBMFF:Brand"));
    }

    #[test]
    fn top_level_xmp_uuid_is_removed()
    {
        let mut uuid_content = XMP_UUID.to_vec();
        uuid_content.extend_from_slice(b"<x:xmpmeta><dc:creator>Eve</dc:creator></x:xmpmeta>");
        let uuid = encode_box(b"uuid", &uuid_content);
        let data = [ftyp_and_mdat(&moov_with_udta_and_meta()), uuid].concat();
        let snapshot = inspect_bytes(&data).expect("inspect");
        assert_eq!(snapshot.tags.get("XMP:creator").map(String::as_str), Some("Eve"));
        let cleaned = sanitize(&data).expect("sanitize").expect("changed");
        let after = inspect_bytes(&cleaned).expect("inspect after");
        assert!(!after.tags.contains_key("XMP:creator"));
        assert!(!after.tags.keys().any(|key| key.starts_with("QuickTime:")));
    }

    #[test]
    fn truncated_isobmff_reports_error()
    {
        assert!(inspect_bytes(b"not an isobmff file").is_err());
        let mut data = encode_box(b"ftyp", b"isom\0\0\0\0");
        data.extend_from_slice(&[0, 0, 0, 20, b'm', b'd', b'a', b't', 1, 2]);
        assert!(inspect_bytes(&data).is_err());
    }

    #[test]
    fn creation_time_conversion_matches_known_epoch()
    {
        assert_eq!(format_mac_time(0), None);
        assert_eq!(format_mac_time(MAC_EPOCH_OFFSET_SECONDS), Some("1970-01-01 00:00:00 UTC".to_string()));
        assert_eq!(format_mac_time(MAC_EPOCH_OFFSET_SECONDS + 86_400), Some("1970-01-02 00:00:00 UTC".to_string()));
    }
}
