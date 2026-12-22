//! Lossless queue between the capture buffers and the SD writer.
//! The producer and consumer are background threads. Neither holds this
//! lock across a filesystem call. Version 10 keeps the v9 header layout
//! and logical byte length, with a packed body. Incompressible parts stay v9.
use super::{MatchQuality, RecordingError};
use super::super::recording::HEADER_LEN;
use std::collections::VecDeque;

const HASHES: usize = 65536;
const MAX_PARTS: usize = 256;

struct Part {
    quality: MatchQuality,
    size: usize,
}

pub(super) struct Backlog {
    data: Vec<u8>,
    limit: usize,
    start: usize,
    parts: VecDeque<Part>,
    positions: Vec<u32>,
}

impl Backlog {
    pub(super) fn new(bytes: usize) -> Result<Self, RecordingError> {
        let limit = bytes.checked_sub(HASHES * 4).ok_or(RecordingError::InvalidLimit)?;
        let mut data = Vec::new();
        data.try_reserve_exact(limit).map_err(RecordingError::Allocation)?;
        let mut positions = Vec::new();
        positions.try_reserve_exact(HASHES).map_err(RecordingError::Allocation)?;
        positions.resize(HASHES, 0);
        Ok(Self { data, limit, start: 0, parts: VecDeque::with_capacity(MAX_PARTS), positions })
    }

    pub(super) fn push(&mut self, input: &[u8], quality: MatchQuality) -> bool {
        if self.parts.len() == MAX_PARTS || input.len() < HEADER_LEN { return false; }
        if self.start != 0 && self.limit - self.data.len() < input.len() {
            self.data.copy_within(self.start.., 0);
            self.data.truncate(self.data.len() - self.start);
            self.start = 0;
        }
        let offset = self.data.len();
        let end = self.limit.min(offset + input.len());
        if end - offset < HEADER_LEN { return false; }
        self.data.extend_from_slice(&input[..HEADER_LEN]);
        let body = &input[HEADER_LEN..];
        if !body.is_empty() && pack(body, &mut self.data, end, &mut self.positions) {
            self.data[offset + 8..offset + 10].copy_from_slice(&10u16.to_le_bytes());
        } else {
            self.data.truncate(offset);
            if end - offset < input.len() { return false; }
            self.data.extend_from_slice(input);
        }
        self.parts.push_back(Part { quality, size: self.data.len() - offset });
        true
    }

    pub(super) fn pop(&mut self, output: &mut Vec<u8>) -> Option<MatchQuality> {
        let part = self.parts.pop_front()?;
        output.clear();
        let bytes = &self.data[self.start..self.start + part.size];
        output.extend_from_slice(bytes);
        self.start += part.size;
        if self.parts.is_empty() {
            self.start = 0;
            self.data.clear();
        }
        Some(part.quality)
    }
}

// Each token is either 1..128 literal bytes or a 4..131 byte copy with
// a 16-bit backwards distance. Nearby repeated observations dominate.
fn pack(src: &[u8], dst: &mut Vec<u8>, end: usize, table: &mut [u32]) -> bool {
    table.fill(u32::MAX);
    let mut i = 0;
    let mut literal = 0;
    while i + 4 <= src.len() {
        let word = u32::from_le_bytes(src[i..i+4].try_into().unwrap());
        let hash = (word.wrapping_mul(0x9e3779b1) >> 16) as usize;
        let prev = std::mem::replace(&mut table[hash], i as u32) as usize;
        if prev >= i || i - prev > u16::MAX as usize || src[prev..prev+4] != src[i..i+4] {
            i += 1;
            continue;
        }
        let mut len = 4;
        let bound = (src.len() - i).min(131);
        while len + 8 <= bound && src[prev+len..prev+len+8] == src[i+len..i+len+8] {
            len += 8;
        }
        while len < bound && src[prev+len] == src[i+len] { len += 1; }
        if len < 5 { i += 1; continue; }
        if !literals(&src[literal..i], dst, end) || dst.len() + 3 >= end { return false; }
        dst.push(128 | (len - 4) as u8);
        dst.extend_from_slice(&((i - prev) as u16).to_le_bytes());
        i += len;
        literal = i;
    }
    literals(&src[literal..], dst, end)
}

fn literals(bytes: &[u8], dst: &mut Vec<u8>, end: usize) -> bool {
    for chunk in bytes.chunks(128) {
        if dst.len() + 1 + chunk.len() >= end { return false; }
        dst.push((chunk.len() - 1) as u8);
        dst.extend_from_slice(chunk);
    }
    true
}

#[cfg(test)]
pub(super) fn expand(bytes: &[u8]) -> Vec<u8> {
    if bytes[8..10] != 10u16.to_le_bytes() { return bytes.to_vec(); }
    let mut raw = bytes[..HEADER_LEN].to_vec();
    raw[8..10].copy_from_slice(&9u16.to_le_bytes());
    unpack(&bytes[HEADER_LEN..], &mut raw);
    raw
}

#[cfg(test)]
fn unpack(mut src: &[u8], dst: &mut Vec<u8>) {
    while let Some((&tag, rest)) = src.split_first() {
        if tag < 128 {
            let (bytes, tail) = rest.split_at(usize::from(tag) + 1);
            dst.extend_from_slice(bytes);
            src = tail;
        } else {
            let distance = u16::from_le_bytes([rest[0], rest[1]]) as usize;
            let mut left = usize::from(tag & 127) + 4;
            let start = dst.len() - distance;
            while left != 0 {
                let n = left.min(dst.len() - start);
                dst.extend_from_within(start..start+n);
                left -= n;
            }
            src = &rest[2..];
        }
    }
}
