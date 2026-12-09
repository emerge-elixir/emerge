//! Byte credits for the mutable compiler, retained records, and all frame
//! generations. Use wide arithmetic *before* provisioning either path. These
//! are capacities, not bytes touched during a layout or allocator statistics.
use super::*;
#[derive(Clone, Copy)]
pub(in crate::tree) struct Sites {
    pub owners: usize,
    pub ports: usize,
    pub images: usize,
    pub escapes: usize,
    pub instances: usize,
    pub hit_instances: usize,
}
impl Sites {
    pub(in crate::tree) fn new(owners: usize, ports: usize, images: usize, escapes: usize) -> Self {
        let instances = if ports != 0 && (ports > 1 || escapes != 0) {
            owners
        } else {
            0
        };
        Self {
            owners,
            ports,
            images,
            escapes,
            instances,
            hit_instances: instances,
        }
    }
    pub(in crate::tree) fn for_tree(
        owners: usize,
        ports: usize,
        images: usize,
        tree: Subtree,
    ) -> Self {
        let mut sites = Self::new(owners, ports, images, tree.escapes);
        // If a resident/departing envelope is larger than this root, retain
        // the unrestricted budget rather than borrowing a live-only proof.
        if tree.count == owners {
            sites.hit_instances = sites.instances.min(tree.hit_program_owners());
        }
        sites
    }
    // One ordinary-content call per unbanded port. Mixed orders can submit
    // two spans per gap (float and inline). Each break contains a nested
    // port or an escape before the next port, and each gap needs an ordinal.
    pub(in crate::tree) fn markers(self) -> usize {
        if self.ports == 0 {
            return 0;
        }
        let gaps = if self.instances == 0 {
            0
        } else {
            self.owners.min(2 * self.ports + self.escapes)
        };
        self.ports + 2 * gaps
    }
}
pub(in crate::tree) fn checked_charge(n: u128) -> Result<usize, String> {
    usize::try_from(n)
        .ok()
        .filter(|n| *n <= 1024 * 1024 * 1024)
        .ok_or_else(|| storage::LIMIT.into())
}
#[derive(Clone, Copy)]
pub(in crate::tree) struct DrawRoom {
    pub(in crate::tree::paint) demand: DrawDemand,
    pub(super) ids: GlyphWidth,
    pub(super) positions: GlyphWidth,
}
impl DrawRoom {
    pub(in crate::tree) fn workspace(
        sites: Sites,
        hit: HitDemand,
        window: Option<DrawDemand>,
        flat: [usize; 8],
        readers: usize,
    ) -> Self {
        let demand = window.unwrap_or_else(|| DrawDemand::full(sites, hit, flat));
        // Only a new exhaustive bank can choose its width. No fitted aperture
        // or detached admission can reinterpret a pinned or partially grown bank.
        let (ids, positions) = if window.is_none() && sites.ports != 0 {
            let v = readers + 2;
            (
                GlyphWidth::choose::<u16>(demand.records, demand.saved.ids, v),
                GlyphWidth::choose::<Point>(demand.records, demand.saved.positions, v),
            )
        } else {
            (GlyphWidth::Compact, GlyphWidth::Compact)
        };
        Self {
            demand,
            ids,
            positions,
        }
    }
    pub(in crate::tree) fn credits(self, readers: usize, b: Budget) -> u128 {
        let d = self.demand;
        let n = d.records as u128;
        let v = readers as u128 + 2;
        Pages::<(Scope, Command), 4>::charge(n, d.saved.commands as u128, v, b)
            + self.ids.charge::<u16>(n, d.saved.ids as u128, v, b)
            + self
                .positions
                .charge::<Point>(n, d.saved.positions as u128, v, b)
            + Pages::<Range<usize>, 8>::charge(d.intervals[0] as u128, d.intervals[1] as u128, v, b)
            + d.compiler.commands as u128 * size_of::<(Scope, Command)>() as u128
            + d.compiler.ids as u128 * size_of::<u16>() as u128
            + d.compiler.positions as u128 * size_of::<Point>() as u128
            + Stock::<Drawing>::charge(n * v, b)
            + Stock::<Node<Local>>::charge((v + 1) * d.nodes as u128, b)
    }
}
pub(in crate::tree) fn charge(
    sites: Sites,
    demand: HitDemand,
    drawing: DrawRoom,
    d: [usize; 8],
    h: [usize; 4],
    readers: usize,
    b: Budget,
) -> Result<usize, String> {
    let Sites {
        owners: n,
        ports,
        images,
        ..
    } = sites;
    if ports == 0 {
        return Ok(0);
    }
    let (n, ports, r) = (n as u128, ports as u128, readers as u128);
    let v = r + 2;
    let [_, _, _, clips, styles, bytes, planes, guards] = d.map(|x| x as u128);
    let [_, masks, inverses, views] = h.map(|x| x as u128);
    let typed = drawing.credits(readers, b)
        + Pages::<Hit, 4>::charge(n, demand.frozen as u128, v, b)
        + Pages::<(Rounded, Mask), 4>::charge(2 * n, clips + masks, v, b)
        + Pages::<Plane, 2>::charge(2 * n, planes + inverses, v, b);
    let members = member_credits(demand.members, readers, b);
    let sides = 1 + u128::from(demand.ordinals != 0);
    let versions = members
        + Stock::<Hits<()>>::charge(n.min(demand.frozen as u128) * v, b)
        + Bindings::charge(sites, r, b)
        + ports * size_of::<Window>() as u128;
    let swatches = if styles == 0 {
        0
    } else {
        let arrays = if bytes == 0 {
            0
        } else {
            (0..=bytes.next_power_of_two().ilog2())
                .map(|i| {
                    let cap = 1u128 << i;
                    pages::Arena::<u8>::page_charge(v * styles.min(bytes / (cap / 2 + 1)), cap, b)
                })
                .sum()
        };
        arrays
            + Stock::<Swatch>::charge(v * styles, b)
            + Pages::<Ref<Swatch>, 4>::charge(n, n + styles, v, b)
            + styles * (size_of::<Key>() + size_of::<Ref<Swatch>>()) as u128
    };
    let scratch = (n + 1) * (size_of::<(Key, [bool; 2], bool)>() as u128)
        + (clips + masks) * size_of::<(Rounded, Mask)>() as u128
        + b.capacity(demand.scratch) as u128 * size_of::<Hit>() as u128
        + (planes + inverses) * size_of::<Plane>() as u128
        + guards * size_of::<pose::ShadowGuard>() as u128
        + views * 2 * size_of::<(Attachment, ScrollHit)>() as u128
        + bytes
        + styles * size_of::<styled::Material>() as u128;
    let markers = sites.markers() as u128
        * ((r + 1) * (size_of::<(Scope, Command)>() + size_of::<Hit>()) as u128
            + size_of::<(Key, Visit, Scope)>() as u128);
    let intervals =
        (1 + sides) * (n.div_ceil(2) + 1) * size_of::<Range<usize>>() as u128 * (100 + b.0 as u128)
            / 100;
    // An impossible detached extent is an admission error, not a partially
    // published tree or an OOM while first exposing a long row.
    checked_charge(
        65536
            + fits::Fits::recording_charge(images as u128, v, b)
            + typed
            + versions
            + swatches
            + scratch
            + intervals
            + markers,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_selects_each_glyph_bank_independently_but_windows_stay_fixed() {
        let sites = Sites::new(64, 1, 0, 0);
        let hit = HitDemand::default();
        let flat = [256, 64, 65_536, 0, 0, 0, 0, 0];
        let room = DrawRoom::workspace(sites, hit, None, flat, 5);
        assert_eq!(
            (room.ids, room.positions),
            (GlyphWidth::Compact, GlyphWidth::Wide)
        );
        let demand = room.demand;
        assert_eq!((demand.saved.ids, demand.saved.positions), (64, 65_536));
        assert_eq!(
            (demand.compiler.ids, demand.compiler.positions),
            (64, 65_536)
        );
        let fixed = DrawRoom::workspace(sites, hit, Some(demand), flat, 5);
        assert_eq!(
            (fixed.ids, fixed.positions),
            (GlyphWidth::Compact, GlyphWidth::Compact)
        );
        assert!(room.credits(5, Budget(0)) < fixed.credits(5, Budget(0)));

        let mut cache = Cache::default();
        cache.set_workspace_banks(room);
        cache.grow_draw(demand, 5, Budget(0)).unwrap();
        // Observe constructed backing, not another call to the price formula.
        let p = &cache.payloads;
        assert_eq!(p.id.usage(), [(0, 7 * 64), (0, 7)]);
        assert_eq!(p.point.usage(), [(0, 7 * (64 + 511)), (0, 7 * 511)]);
        assert_eq!(
            p.point.free_leaf_payload_bytes(),
            7 * (64 + 511) * 128 * size_of::<Point>()
        );
    }
}
