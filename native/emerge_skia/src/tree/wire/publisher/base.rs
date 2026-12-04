//! One plan for the flat live builder/readers. Recording admission still
//! takes the full draw envelope (its fallback can compile the whole order).
use super::*;

pub(super) struct FlatRoom {
    pub draw: [usize; 8],
    pub hit: [usize; 4],
    pub stack: usize,
    pub indexed: bool,
}
impl FlatRoom {
    pub fn new(
        full: [usize; 8],
        hit: [usize; 4],
        stack: usize,
        window: bool,
        indexed: bool,
    ) -> Self {
        let mut draw = full;
        let mut hit = hit;
        if window {
            draw[..3].copy_from_slice(&[4, 0, 0]);
        }
        if !indexed {
            draw[3..6].fill(0);
            hit[1] = 0;
        }
        Self {
            draw,
            hit,
            stack,
            indexed,
        }
    }
}

// All extents here have already spent the writer's headroom. Provision a
// fresh workspace; replacements have their own grant, never a borrowed bank.
pub(super) struct BaseRoom {
    pub framed: bool,
    pub turnover: bool,
    pub compact_rows: bool,
    pub keys: usize,
    pub sites: paint::Sites,
    pub glyph_peak: usize,
    pub words: usize,
    pub mounts: usize,
    pub groups: usize,
    pub stops: usize,
    pub complex_hits: bool,
    pub flat: FlatRoom,
}
impl BaseRoom {
    // At half load hashbrown can remove tombstones in place on a fitting
    // detach/remount, without allocating a second ID table on the layout thread.
    fn id_capacity(&self) -> usize {
        self.sites.owners * (1 + usize::from(self.turnover))
    }
    pub fn reserve(&self, t: &mut Tree) -> Result<()> {
        let Self {
            framed,
            turnover: _,
            compact_rows,
            keys,
            glyph_peak,
            words,
            mounts,
            groups,
            stops,
            sites,
            complex_hits,
            ref flat,
        } = *self;
        let paint::Sites {
            owners,
            ports,
            images,
            escapes,
            ..
        } = sites;
        let e = &mut t.elements;
        e.slots = Mounts::layout();
        e.attrs.version = Some(Default::default());
        e.slots.try_reserve(keys).map_err(pool::capacity_error)?;
        e.ids
            .try_reserve(self.id_capacity())
            .map_err(pool::capacity_error)?;
        pool::reserve(&mut e.touched, owners)?;
        t.layers.parts = if framed {
            paint::Parts::framed()?
        } else {
            paint::Parts::new(compact_rows)
        };
        t.layers.parts.reserve(keys)?;
        t.layers.reserve(keys, owners)?;
        t.layers.reserve_ranks(keys, mounts)?;
        t.layers.text.ensure(glyph_peak, owners, Budget(0))?;
        t.output.reserve_flat(
            flat.draw,
            flat.hit,
            flat.stack,
            flat.indexed.then_some(keys),
        )?;
        t.layers.reserve_projection(ports, keys, complex_hits)?;
        t.output.reserve_bands(escapes, groups, Budget(0))?;
        t.output.reserve_navigation(stops, ports, Budget(0))?;
        if !framed {
            t.layers
                .paragraphs
                .reserve(keys, owners, words, Budget(0))?;
        }
        e.images.reserve(keys, images, Budget(0))?;
        t.output.fits.reserve(images, Budget(0))?;
        let mut batch = Batch::default();
        batch.reserve_display(owners)?;
        t.wire.patch = Some(batch);
        Ok(())
    }
    pub fn price<const FUNDED: bool>(&self) -> [(&'static str, u128); 10] {
        use base_price::{array, hash, secondary};
        let [keys, owners, words, mounts, groups, stops, ports, images] = [
            self.keys,
            self.sites.owners,
            self.words,
            self.mounts,
            self.groups,
            self.stops,
            self.sites.ports,
            self.sites.images,
        ]
        .map(|x| x as u128);
        let flat = &self.flat;
        [
            // Fixed slack is explicit, not disguised as an occurrence charge.
            // Holds default sentinels, Arc/reader shells, boxed Tree and grant.
            (
                "fixed allowance",
                base_price::allocation::<FUNDED>(
                    (65536 + paint::covered_frame_bytes(SESSION_READERS)) as u128,
                ),
            ),
            (
                "mounts, ids and touched",
                secondary::<FUNDED, Mount>(keys)
                    + hash::<FUNDED, u64, Key>(self.id_capacity() as u128)
                    + array::<FUNDED, Key>(owners),
            ),
            (
                "layout layers",
                Layers::base_bytes::<FUNDED>(keys, owners, mounts)
                    + u128::from(self.framed) * paint::Parts::frame_bytes::<FUNDED>()
                    + if self.compact_rows {
                        secondary::<FUNDED, paint::DrawPart>(keys)
                    } else {
                        secondary::<FUNDED, paint::Composition>(keys)
                    },
            ),
            (
                "text",
                text::TextStore::base_bytes::<FUNDED>(self.glyph_peak as u128, owners),
            ),
            (
                "flat builder/readers and traversal",
                paint::flat_bytes::<FUNDED>(flat.draw, flat.hit, flat.stack, SESSION_READERS),
            ),
            (
                "projection and scroll",
                scroll::Ports::base_bytes::<FUNDED>(ports, keys, owners, self.complex_hits),
            ),
            (
                "flat auxiliary and fits",
                paint::auxiliary_bytes::<FUNDED>(
                    keys,
                    flat.indexed,
                    self.sites,
                    groups,
                    stops,
                    SESSION_READERS,
                ),
            ),
            (
                "paragraphs",
                u128::from(!self.framed)
                    * paragraph::Paragraphs::base_bytes::<FUNDED>(keys, owners, words),
            ),
            (
                "image subscriptions",
                images::Images::base_bytes::<FUNDED>(keys, images),
            ),
            ("display domains", Batch::display_bytes::<FUNDED>(owners)),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_plan_selects_shell_and_optional_stores_independently() {
        let draw = [300, 250, 250, 7, 2, 42, 6, 3];
        let hit = [8, 9, 6, 3];
        for window in [false, true] {
            for indexed in [false, true] {
                let f = FlatRoom::new(draw, hit, 30, window, indexed);
                assert_eq!(
                    f.draw[..3],
                    if window { [4, 0, 0] } else { [300, 250, 250] }
                );
                assert_eq!(f.draw[3..6], if indexed { [7, 2, 42] } else { [0, 0, 0] });
                assert_eq!(f.draw[6..], [6, 3]);
                assert_eq!(f.hit, [8, if indexed { 9 } else { 0 }, 6, 3]);
            }
        }
    }

    #[test]
    fn sparse_key_growth_does_not_inflate_text_batch_or_frame_banks() {
        let mut room = BaseRoom {
            framed: false,
            turnover: true,
            compact_rows: false,
            keys: 1024,
            sites: paint::Sites::new(1024, 2, 3, 1),
            glyph_peak: 6144,
            words: 256,
            mounts: 7,
            groups: 2,
            stops: 10,
            complex_hits: true,
            flat: FlatRoom::new(
                [4000, 3072, 3072, 12, 2, 42, 4, 2],
                [40, 12, 4, 2],
                1750,
                false,
                true,
            ),
        };
        let dense = room.price::<false>();
        room.keys *= 4;
        let sparse = room.price::<false>();
        for ((store, a), (s, b)) in dense.into_iter().zip(sparse) {
            assert_eq!(store, s);
            match store {
                "mounts, ids and touched"
                | "layout layers"
                | "projection and scroll"
                | "paragraphs"
                | "image subscriptions"
                | "flat auxiliary and fits" => assert!(b > a, "{store}"),
                _ => assert_eq!(a, b, "{store}"),
            }
        }
        let mut tree = Tree::for_session(0);
        room.reserve(&mut tree).unwrap();
        assert_eq!(tree.elements.slots.capacity(), room.keys);
        assert_eq!(tree.layers.owners, room.sites.owners);
        assert_eq!(tree.layers.projected.capacity(), room.keys);
        assert_eq!(tree.layers.hit_locals.capacity(), room.keys);
        assert_eq!(tree.layers.text.glyphs.capacity(), room.glyph_peak);
    }
}
