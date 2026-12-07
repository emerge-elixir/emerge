//! Incremental live wire input. Keep attribute blocks and decoded child IDs,
//! not a concatenation of the transport. Even an unaligned BEAM sub-binary
//! is inspected only a bounded piece at a time after writer admission.
use super::*;
use crate::tree::declaration::Raw;
use smallvec::SmallVec;
mod child_ids;
use crate::raster_assets::{Digest, Media, digest};
use child_ids::ChildIds;
pub(crate) const CHUNK: usize = 4096;
#[derive(Default)]
struct Row {
    id: u64,
    tag: u8,
    attrs: Option<usize>,
    order: Option<ChildIds>,
    mounted: Vec<[u8; 9]>,
}
struct RawBlock {
    tag: u8,
    raw: Raw,
}
pub(crate) struct Rows {
    blocks: SmallVec<[RawBlock; 4]>,
    _table: Option<storage::Grant>,
    pub(super) document: storage::Allowance,
    media: storage::Allowance,
    _wire: storage::Grant,
    _rows: Option<storage::Grant>,
    header: Option<(u64, u64)>,
    records: SmallVec<[Row; 8]>,
    pub(super) defs: media::Definitions,
}
enum Field {
    Header,
    Record,
    TableCount,
    TableBlock,
    Index,
    RawSize,
    Raw,
    Count,
    Child,
    Nearby,
    Mount,
    Done,
}
pub(crate) struct Stream {
    rows: Rows,
    size: usize,
    offset: usize,
    field: Field,
    small: [u8; 25],
    used: usize,
    left: usize,
    count: usize,
    order: bool,
    table: bool,
    blocks: usize,
}
impl Stream {
    pub fn bounded(size: usize, storage: &storage::Storage) -> Result<Self> {
        if size > MAX_BYTES {
            return Err("edit exceeds storage limit".into());
        }
        let mut document = storage.document.allowance();
        Ok(Self {
            rows: Rows {
                _wire: document.reserve(size + CHUNK)?,
                document,
                media: storage.media.allowance(),
                _rows: None,
                header: None,
                records: SmallVec::new(),
                blocks: SmallVec::new(),
                _table: None,
                defs: Default::default(),
            },
            size,
            offset: 0,
            field: if size == 0 {
                Field::Done
            } else {
                Field::Header
            },
            small: [0; 25],
            used: 0,
            left: 0,
            count: 0,
            order: false,
            table: false,
            blocks: 0,
        })
    }
    fn row_end(&mut self) {
        self.field = if self.rows.records.len() == self.count {
            Field::Done
        } else {
            Field::Record
        };
    }
    fn next_block(&mut self) {
        if self.rows.blocks.len() == self.blocks {
            self.row_end();
        } else {
            self.field = Field::TableBlock;
        }
    }
    fn after_raw(&mut self) {
        if self.order {
            self.field = Field::Count;
        } else {
            self.row_end();
        }
    }
    pub fn push(&mut self, offset: usize, mut data: &[u8]) -> Result<()> {
        if offset != self.offset
            || data.len() > CHUNK
            || data.is_empty()
            || data.len() > self.size - self.offset
        {
            return Err("invalid edit slice".into());
        }
        while !data.is_empty() {
            let need = match self.field {
                Field::Header => 25,
                Field::Record => 10,
                Field::TableBlock => 5,
                Field::Index | Field::TableCount | Field::RawSize => 4,
                Field::Count | Field::Nearby => 2,
                Field::Child => 8,
                Field::Mount => 9,
                Field::Done => return Err("trailing patch bytes".into()),
                Field::Raw => {
                    let n = self.left.min(data.len());
                    self.rows
                        .blocks
                        .last_mut()
                        .unwrap()
                        .raw
                        .extend_from_slice(&data[..n]);
                    self.left -= n;
                    self.offset += n;
                    data = &data[n..];
                    if self.left == 0 {
                        if self.table {
                            self.next_block();
                        } else {
                            self.after_raw();
                        }
                    }
                    continue;
                }
            };
            let n = (need - self.used).min(data.len());
            self.small[self.used..self.used + n].copy_from_slice(&data[..n]);
            self.used += n;
            self.offset += n;
            data = &data[n..];
            if self.used != need {
                continue;
            }
            self.used = 0;
            let mut r = Reader(&self.small[..need]);
            match self.field {
                Field::Header => {
                    self.table = r.table_version()?;
                    self.rows.header = Some((r.id()?, r.id()?));
                    self.count = r.long()?;
                    if self.count > 1_000_000 || self.count > (self.size - 25) / 10 {
                        return Err("invalid record count".into());
                    }
                    // Legacy rows may each introduce a distinct raw block.
                    // Reserve that directory exactly, not amortized Vec slack.
                    let legacy = usize::from(!self.table) * size_of::<RawBlock>();
                    self.rows._rows = Some(
                        self.rows
                            .document
                            .reserve(self.count * (size_of::<Row>() + 32 + legacy))?,
                    );
                    self.rows
                        .records
                        .try_reserve_exact(self.count)
                        .map_err(pool::capacity_error)?;
                    if self.table {
                        self.field = Field::TableCount
                    } else {
                        self.row_end();
                    }
                }
                Field::TableCount => {
                    self.blocks = table_length(r.long()?, self.count, self.size - self.offset)?;
                    self.rows._table = Some(self.rows.document.reserve(
                        self.blocks * (size_of::<RawBlock>() + size_of::<batch::Definition>() + 16),
                    )?);
                    self.rows
                        .blocks
                        .try_reserve_exact(self.blocks)
                        .map_err(pool::capacity_error)?;
                    self.next_block();
                }
                Field::Index => {
                    let index = r.long()?;
                    let row = self.rows.records.last_mut().unwrap();
                    if self.rows.blocks.get(index).is_none_or(|d| d.tag != row.tag) {
                        return Err("invalid attribute table reference".into());
                    }
                    row.attrs = Some(index);
                    self.after_raw();
                }
                Field::Record => {
                    let id = r.id()?;
                    let tag = r.byte()?;
                    let flags = r.byte()?;
                    if flags > 3 {
                        return Err("invalid record flags".into());
                    }
                    self.rows.records.push(Row {
                        id,
                        tag,
                        ..Default::default()
                    });
                    self.order = flags & 2 != 0;
                    if flags & 1 != 0 {
                        self.field = if self.table {
                            Field::Index
                        } else {
                            Field::RawSize
                        };
                    } else {
                        self.after_raw();
                    }
                }
                Field::RawSize | Field::TableBlock => {
                    let tag = if self.table {
                        r.byte()?
                    } else {
                        if self.rows.blocks.is_empty() {
                            self.rows
                                .blocks
                                .try_reserve_exact(self.count)
                                .map_err(pool::capacity_error)?;
                        }
                        let row = self.rows.records.last_mut().unwrap();
                        row.attrs = Some(self.rows.blocks.len());
                        row.tag
                    };
                    let len = r.long()?;
                    if len < 2 || len > self.size - self.offset {
                        return Err("truncated EMRG data".into());
                    }
                    let mut raw = Raw::new();
                    raw.try_reserve_exact(len).map_err(pool::capacity_error)?;
                    self.rows.blocks.push(RawBlock { tag, raw });
                    self.left = len;
                    self.field = Field::Raw;
                }
                Field::Count => {
                    self.left = r.count()?;
                    if self.left > (self.size - self.offset) / 8 {
                        return Err("truncated EMRG data".into());
                    }
                    self.rows.records.last_mut().unwrap().order = Some(ChildIds::default());
                    self.field = if self.left == 0 {
                        Field::Nearby
                    } else {
                        Field::Child
                    };
                }
                Field::Child => {
                    self.rows
                        .records
                        .last_mut()
                        .unwrap()
                        .order
                        .as_mut()
                        .unwrap()
                        .push(r.id()?, self.left)?;
                    self.left -= 1;
                    if self.left == 0 {
                        self.field = Field::Nearby
                    };
                }
                Field::Nearby => {
                    self.left = r.count()?;
                    if self.left > (self.size - self.offset) / 9 {
                        return Err("truncated EMRG data".into());
                    }
                    if self.left == 0 {
                        self.row_end();
                    } else {
                        self.rows
                            .records
                            .last_mut()
                            .unwrap()
                            .mounted
                            .try_reserve_exact(self.left)
                            .map_err(pool::capacity_error)?;
                        self.field = Field::Mount;
                    }
                }
                Field::Mount => {
                    self.rows
                        .records
                        .last_mut()
                        .unwrap()
                        .mounted
                        .push(r.array()?);
                    self.left -= 1;
                    if self.left == 0 {
                        self.row_end();
                    }
                }
                _ => unreachable!(),
            }
        }
        Ok(())
    }
    pub fn finish(self) -> Result<Rows> {
        if self.offset == self.size && matches!(self.field, Field::Done) {
            Ok(self.rows)
        } else {
            Err("truncated EMRG data".into())
        }
    }
}
impl Rows {
    /// Called only on an empty internal font notice (no membership changes).
    /// Replay raw font declarations once per shared block, not once per owner.
    pub(super) fn rebind_fonts(
        &mut self,
        b: &mut batch::Batch,
        e: &Elements,
        budget: Budget,
        new_name: bool,
    ) -> Result<Vec<storage::Grant>> {
        let n = e.slots.len();
        let version = e.attrs.version.as_ref().unwrap();
        // Only unknown names (formerly decoded as Sans) may have gained an
        // ordinal. A new variant of a known name needs no block copies.
        let candidates = || {
            e.slots
                .iter()
                .filter(|(_, m)| !m.private())
                .filter_map(|(k, m)| {
                    let block = &version.get(k).unwrap().block;
                    (block.attrs.family == Some(Family::Sans)
                        || block.attrs.states.fonts.faces & Family::Sans.bit() != 0)
                        .then_some((k, m, block))
                })
        };
        let owners = if new_name { candidates().count() } else { 0 };
        let scratch = batch::Batch::display_bytes::<true>(n as u128)
            + budget.capacity(owners) as u128 * (size_of::<batch::Edit>() + 512) as u128;
        let mut grants = vec![
            self.document
                .reserve(usize::try_from(scratch).map_err(|_| storage::LIMIT)?)?,
        ];
        if owners != 0 {
            b.reserve(owners)?;
        }
        b.reserve_display(n)?;
        if owners == 0 {
            return Ok(grants);
        }
        let mut indices = HashMap::new();
        for (k, m, block) in candidates() {
            let index = match indices.entry(std::sync::Arc::as_ptr(block)) {
                std::collections::hash_map::Entry::Occupied(o) => *o.get(),
                std::collections::hash_map::Entry::Vacant(v) => {
                    grants.push(
                        self.document
                            .reserve(block.raw.len() + 2 * size_of::<batch::Definition>() + 256)?,
                    );
                    let parsed = decode_funded(
                        &block.raw,
                        m.shape,
                        Some(&mut self.document),
                        &b.catalog,
                        b.live,
                    )?;
                    let at = self.blocks.len();
                    self.blocks.push(RawBlock {
                        tag: m.shape as u8,
                        raw: block.raw.clone(),
                    });
                    *v.insert(b.define(m.shape, parsed, at..at + 1))
                }
            };
            let i = b.old(e, k, budget)?;
            b.reference(i, index, block.raw.len())?;
        }
        Ok(grants)
    }
    pub(super) fn raw(&self, r: &Range<usize>) -> &[u8] {
        &self.blocks[r.start].raw
    }
    pub(super) fn take(&mut self, r: &Range<usize>) -> Raw {
        let mut raw = std::mem::take(&mut self.blocks[r.start].raw);
        raw.shrink_to_fit(); // compacted inline media must not pin its original capacity
        raw
    }
    pub(super) fn validate(
        &mut self,
        b: &mut batch::Batch,
        e: &Elements,
        prev: Option<Key>,
        budget: Budget,
    ) -> Result<()> {
        let Some((target, root)) = self.header else {
            b.rebase(prev.map(|k| e.slots[k].id));
            return Ok(());
        };
        let target = b.begin(e, prev, target, self.records.len(), budget)?;
        if self._table.is_none() {
            self._table = Some(
                self.document
                    .reserve(self.blocks.len() * (size_of::<batch::Definition>() + 16))?,
            );
        }
        pool::reserve(&mut b.definitions, self.blocks.len())?;
        for (index, block) in self.blocks.iter_mut().enumerate() {
            let shape = Shape::from_tag(block.tag)?;
            let raw = &mut block.raw;
            let mut parsed =
                decode_funded(raw, shape, Some(&mut self.document), &b.catalog, b.live)?;
            if shape == Shape::Image {
                let src = parsed.0.image_src.get(raw);
                if src[0] == 3 {
                    let id: Digest = src[1..33].try_into().unwrap();
                    let data = &src[37..];
                    if digest(data) != id {
                        return Err("inline image digest mismatch".into());
                    }
                    let span = range(raw, src);
                    let payload = span.start + 37..span.end;
                    if let Some(existing) =
                        self.defs.get(&id).or_else(|| e.media.find(&id)).cloned()
                    {
                        if existing.bytes() != data {
                            return Err("conflicting inline image definitions".into());
                        }
                        self.defs.entry(id).or_insert(existing);
                        // Deduplicate without allocating a second large attribute block.
                        raw[span.start] = 4;
                        raw.copy_within(span.end.., span.start + 33);
                        raw.truncate(raw.len() - (span.len() - 33));
                    } else {
                        let lease = self.media.reserve(raw.capacity() + 256)?;
                        let mut compact = Raw::with_capacity(raw.len() - (span.len() - 33));
                        compact.extend_from_slice(&raw[..span.start]);
                        compact.push(4);
                        compact.extend(id);
                        compact.extend_from_slice(&raw[span.end..]);
                        let original = std::mem::replace(raw, compact);
                        self.defs
                            .insert(id, Media::adopt(original.into_vec(), payload, lease));
                    }
                    parsed =
                        decode_funded(raw, shape, Some(&mut self.document), &b.catalog, b.live)?;
                }
            }
            b.define(shape, parsed, index..index + 1);
        }
        for row in &self.records {
            let shape = Shape::from_tag(row.tag)?;
            let flags = u8::from(row.attrs.is_some()) + 2 * u8::from(row.order.is_some());
            let i = b.entry(e, row.id, shape, flags, budget)?;
            if let Some(index) = row.attrs {
                b.reference(i, index, self.blocks[index].raw.len())?;
            }
            if let Some(order) = &row.order {
                let (count, ids) = order.ids();
                b.wire_order(i, count, ids, &row.mounted, budget)?;
            }
        }
        b.prove(e, prev, target, (root != 0).then_some(root), budget)
    }
}
