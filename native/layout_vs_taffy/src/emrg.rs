//! Minimal EMRG v11 box declarations, encoded once outside measurement.
use crate::scene::{BoxStyle, Node, Width};
use std::collections::HashMap;

fn attrs(style: BoxStyle) -> Vec<u8> {
    let mut raw = 4_u16.to_be_bytes().to_vec();
    match style.width {
        Width::Fill => raw.extend([1, 0]),
        Width::Content => raw.extend([1, 1]),
        Width::Px(w) => {
            raw.extend([1, 2]);
            raw.extend(f64::from(w).to_be_bytes());
        }
    }
    if let Some(h) = style.height {
        raw.extend([2, 2]);
        raw.extend(f64::from(h).to_be_bytes());
    } else {
        raw.extend([2, 1]);
    }
    raw.extend([3, 0]);
    raw.extend(f64::from(style.padding).to_be_bytes());
    raw.push(4);
    raw.extend(f64::from(style.gap).to_be_bytes());
    raw
}

pub fn encode(nodes: &[Node], patch: bool) -> Vec<u8> {
    let mut table = HashMap::new();
    let mut defs = Vec::new();
    let mut records = Vec::new();
    for (i, node) in nodes.iter().enumerate() {
        let kind = node.style.kind as u8;
        let next = table.len() as u32;
        let index = table.entry(node.style).or_insert_with(|| {
            let raw = attrs(node.style);
            defs.push(kind);
            defs.extend((raw.len() as u32).to_be_bytes());
            defs.extend(raw);
            next
        });
        records.extend((i as u64 + 1).to_be_bytes());
        records.extend([kind, if patch { 1 } else { 3 }]);
        records.extend(index.to_be_bytes());
        if !patch {
            records.extend(u16::try_from(node.children.len()).unwrap().to_be_bytes());
            records.extend(
                node.children
                    .iter()
                    .flat_map(|&c| (c as u64 + 1).to_be_bytes()),
            );
            records.extend([0, 0]);
        }
    }
    let mut wire = b"EMRG\x0b".to_vec();
    wire.extend(u64::from(patch).to_be_bytes());
    wire.extend((nodes.len() as u64).to_be_bytes());
    wire.extend((nodes.len() as u32).to_be_bytes());
    wire.extend((table.len() as u32).to_be_bytes());
    wire.extend(defs);
    wire.extend(records);
    wire
}
