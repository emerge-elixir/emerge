//! Validate both ingresses without allocating. The wire is unchanged;
//! only live bound blocks get a sorted index. Lookup touches one key on one
//! installed stop, never another occurrence or the current writer's table.
use super::{
    storage,
    wire::{self, Reader},
};
use crate::keys::CanonicalKey;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Phase {
    Down,
    Up,
    Press,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hold {
    None,
    Repeat,
    Event,
}
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct VirtualKey<T> {
    pub key: Option<CanonicalKey>,
    pub mods: u8,
    pub text: Option<T>,
    pub hold: Hold,
    pub hold_ms: u32,
    pub repeat_ms: u32,
}
fn read_soft<'a, T>(
    r: &mut Reader<'a>,
    text: impl FnOnce(&'a str) -> T,
) -> Result<VirtualKey<T>, String> {
    let tag = r.byte()?;
    let hold = match r.byte()? {
        0 => Hold::None,
        1 => Hold::Repeat,
        2 => Hold::Event,
        _ => return Err("invalid virtual key hold".into()),
    };
    let hold_ms = r.long()? as u32;
    let repeat_ms = r.long()? as u32;
    if tag > 2 || repeat_ms == 0 {
        return Err("invalid virtual key tap or repeat interval".into());
    }
    let text = if tag != 1 {
        Some(text(r.string()?))
    } else {
        None
    };
    let (key, mods) = if tag != 0 {
        (
            Some(CanonicalKey::from_atom_name(r.string()?).ok_or("invalid virtual key name")?),
            r.byte()?,
        )
    } else {
        (None, 0)
    };
    if mods > 15 || !r.0.is_empty() {
        return Err("invalid virtual key modifiers or trailing bytes".into());
    }
    Ok(VirtualKey {
        key,
        mods,
        text,
        hold,
        hold_ms,
        repeat_ms,
    })
}
const PHASES: [Phase; 3] = [Phase::Down, Phase::Up, Phase::Press];
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Offsets {
    soft: (u32, u32),
    at: [u32; 3],
    count: u32,
    bytes: u32,
}
impl Offsets {
    pub fn soft(&mut self, raw: &[u8], payload: &[u8]) -> Result<(), String> {
        if self.soft.0 != 0 {
            return Err("duplicate virtual key".into());
        }
        read_soft(&mut Reader(payload), |s| s)?;
        self.soft = (wire::range(raw, payload).start as u32, payload.len() as u32);
        Ok(())
    }
    pub fn decode(&mut self, tag: u8, raw: &[u8], payload: &[u8]) -> Result<(), String> {
        let at = &mut self.at[(tag - 68) as usize];
        if *at != 0 {
            return Err("duplicate key binding list".into());
        }
        *at = wire::range(raw, payload).start as u32;
        let mut r = Reader(payload);
        for _ in 0..r.count()? {
            let e = entry(&mut r, raw, PHASES[(tag - 68) as usize])?;
            self.count += 1;
            self.bytes += u32::from(e.len);
        }
        if !r.0.is_empty() {
            return Err("trailing key binding bytes".into());
        }
        Ok(())
    }
    fn list(self, raw: &[u8], p: Phase) -> &[u8] {
        let at = self.at[p as usize] as usize;
        if at == 0 {
            return &[];
        }
        let n = u32::from_be_bytes(raw[at - 4..at].try_into().unwrap()) as usize;
        &raw[at..at + n]
    }
    pub fn credit(self) -> usize {
        if self.count == 0 && self.soft.0 == 0 {
            0
        } else {
            size_of::<Index>()
                + 3 * 64
                + self.count as usize * size_of::<Entry>()
                + self.bytes as usize
                + self.soft.1 as usize
                + usize::from(self.soft.0 != 0) * 64
        }
    }
    pub fn compile(self, raw: &[u8], backing: &mut storage::Grant) -> Option<Arc<Index>> {
        if self.count == 0 && self.soft.0 == 0 {
            return None;
        }
        let grant = backing.split(self.credit());
        let mut entries = Vec::with_capacity(self.count as usize);
        for p in PHASES {
            let mut r = Reader(self.list(raw, p));
            if !r.0.is_empty() {
                let n = r.count().unwrap();
                entries.extend((0..n).map(|_| entry(&mut r, raw, p).expect("validated binding")));
            }
        }
        // A repeated declaration can send duplicate down/up actions; the
        // reference arms a given completed-press route only once.
        entries.sort_unstable_by(|a, b| {
            (a.group(), a.matcher, a.route(raw))
                .cmp(&(b.group(), b.matcher, b.route(raw)))
                .then(a.start.cmp(&b.start))
        });
        entries.dedup_by(|b, a| {
            a.phase == Phase::Press
                && a.group() == b.group()
                && a.matcher == b.matcher
                && a.route(raw) == b.route(raw)
        });
        entries.sort_unstable_by_key(|e| (e.group(), e.start));
        // Readers pin just the routes, never the block's text, images or unrelated style.
        let mut routes = String::with_capacity(self.bytes as usize);
        for e in &mut entries {
            let at = routes.len();
            routes.push_str(e.route(raw));
            e.start = at as u32;
        }
        Some(Arc::new(Index {
            soft: (self.soft.0 != 0).then(|| {
                let (at, len) = self.soft;
                read_soft(
                    &mut Reader(&raw[at as usize..(at + len) as usize]),
                    Box::<str>::from,
                )
                .expect("validated virtual key")
            }),
            entries,
            routes,
            grant,
        }))
    }
}
#[derive(Debug)]
pub(super) struct Index {
    pub soft: Option<VirtualKey<Box<str>>>,
    entries: Vec<Entry>,
    routes: String,
    pub grant: storage::Grant,
}
impl PartialEq for Index {
    fn eq(&self, other: &Self) -> bool {
        self.entries == other.entries && self.routes == other.routes && self.soft == other.soft
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Entry {
    start: u32,
    len: u16,
    key: CanonicalKey,
    phase: Phase,
    matcher: u8,
}
fn entry(r: &mut Reader, raw: &[u8], phase: Phase) -> Result<Entry, String> {
    let route = r.string()?;
    let key = CanonicalKey::from_atom_name(r.string()?).ok_or("invalid key binding name")?;
    let mods = r.byte()?;
    let mode = r.byte()?;
    if mods > 15 || mode > 1 {
        return Err("invalid key binding modifiers or mode".into());
    }
    Ok(Entry {
        start: wire::range(raw, route.as_bytes()).start as u32,
        len: route.len() as u16,
        key,
        phase,
        matcher: mods | mode << 4,
    })
}
impl Entry {
    fn group(&self) -> (u8, u8) {
        (self.key as u8, self.phase as u8)
    }
    fn route<'a>(&self, raw: &'a [u8]) -> &'a str {
        std::str::from_utf8(&raw[self.start as usize..self.start as usize + self.len as usize])
            .unwrap()
    }
}
#[derive(Clone, Copy, Default)]
pub(crate) struct Bindings<'a>(Option<&'a Index>);
impl<'a> Bindings<'a> {
    pub(super) fn from_index(b: &'a Index) -> Self {
        Self(Some(b))
    }
    fn entries(self, key: CanonicalKey, p: Phase) -> impl Iterator<Item = (u8, &'a str)> {
        let group = (key as u8, p as u8);
        self.0.into_iter().flat_map(move |b| {
            let v = &b.entries;
            let i = v.partition_point(|e| e.group() < group);
            v[i..]
                .iter()
                .take_while(move |e| e.group() == group)
                .map(|e| {
                    (
                        e.matcher,
                        &b.routes[e.start as usize..e.start as usize + e.len as usize],
                    )
                })
        })
    }
    pub fn winner(self, key: CanonicalKey, p: Phase, mods: u8) -> Option<u8> {
        self.entries(key, p)
            .find(|(m, _)| matches_mods(*m, mods))
            .map(|(m, _)| m)
    }
    pub fn routes(self, key: CanonicalKey, p: Phase, matcher: u8) -> impl Iterator<Item = &'a str> {
        self.entries(key, p)
            .filter_map(move |(m, r)| (m == matcher).then_some(r))
    }
    pub fn same(self, other: Self) -> bool {
        match (self.0, other.0) {
            (Some(a), Some(b)) => std::ptr::eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }
}
pub(crate) fn matches_mods(m: u8, mods: u8) -> bool {
    if m < 16 {
        mods == m
    } else {
        mods & (m & 15) == m & 15
    }
}
