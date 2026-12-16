use super::*;

// Check the actual DMA-BUF after fence handoff, without a Skia readback
// flushing or otherwise changing the producer's draw sequence.
#[cfg(all(feature = "wayland", feature = "vulkan", feature = "bench-diagnostics"))]
#[test]
#[ignore = "requires an explicit Vulkan render node with mappable PRIME buffers"]
fn vulkan_prime_counter_matches_direct_after_export() {
    use crate::{
        session::{
            prime_output::{device::Device, export::Export},
            video::prime::packed,
        },
        tree::{
            GeometryPainter,
            renderer_bench::{CachedReplay, Frame},
        },
    };
    let node = std::env::var("EMERGE_DRM_TEST_RENDER_NODE").unwrap();
    let size = (1200, 960);
    let bytes = 1200 * 960 * 4;
    // A single media reader can use at most half the account.
    let quota = crate::tree::storage::Storage::with_limits(0, 0, 2 * bytes).media;
    let (mut device, _) = Device::probe(Some(&node), size, false, Some(&quota), |m| m == 0)
        .unwrap()
        .unwrap();
    assert_eq!(quota.bytes(), (bytes, bytes));
    let dev = device.dev.clone();
    let read = |export: &Export| {
        let rect = video_interop::Rect {
            x: 0,
            y: 0,
            width: size.0,
            height: size.1,
        };
        let acquired = packed::acquire(export, size, rect).unwrap();
        assert_eq!(acquired.modifier, 0);
        vulkan::read(&dev, acquired).unwrap()
    };
    let load = |name: &str| std::fs::read(format!("../../bench/renderer/{name}")).unwrap();
    let frames = Frame::sequence([&load("panel.emrg"), &load("counter.patch")]);
    let mut painter = GeometryPainter::default();
    let pinned = frames.each_ref().map(|frame| {
        device
            .draw(false, |canvas| painter.record(canvas, &frame.0))
            .unwrap()
    });
    let reference = pinned.each_ref().map(read);
    assert!(reference[0] != reference[1]);
    let mut cache = CachedReplay::default();
    cache.0.disjoint_prefix = true;
    for i in 0..512 {
        let index = i % 2;
        let export = device
            .draw(false, |canvas| {
                painter.record_probe(canvas, &frames[index].0, &mut cache.0)
            })
            .unwrap();
        assert!(
            read(&export) == reference[index],
            "different Vulkan PRIME pixels at frame {i}"
        );
    }
    assert_eq!(cache.hits(), 510);
    drop(cache);
    drop(device);
    assert_eq!(quota.bytes(), (0, bytes));
    for (export, expected) in pinned.iter().zip(reference) {
        assert!(
            read(export) == expected,
            "a later draw modified a leased export"
        );
    }
}

#[cfg(all(feature = "drm", feature = "vulkan"))]
impl Port {
    pub(in crate::session) fn check_on(&self, node: &str) -> Image {
        use crate::tree::storage::Storage;
        use std::{
            fs::OpenOptions,
            os::fd::{AsRawFd, FromRawFd, OwnedFd},
        };
        use video_interop::{OwnedAcquireSync, OwnedStorage};
        let dev = gbm::Device::new(
            OpenOptions::new()
                .read(true)
                .write(true)
                .open(node)
                .unwrap(),
        )
        .unwrap();
        let quota = Storage::with_limits(0, 0, 1 << 22).media;
        let reg = Mutex::new(Registry::default());
        reg.lock().unwrap().activate(&["probe"]);
        let import = |f, fmt, quota| {
            let ticket = reg.lock().unwrap().ticket("probe").unwrap();
            self.import("probe", ticket, &reg, f, Some(fmt), quota)
        };
        let imgs = layout::FORMATS.map(|(fourcc, name)| {
            assert!(
                self.names().contains(&name.to_string()),
                "missing {name}: {:?}",
                self.names()
            );
            let (mut f, fmt, expected) = probe::fixture(&dev, fourcc).unwrap();
            let OwnedStorage::DmaBuf(d) = &f.storage else {
                unreachable!()
            };
            #[repr(C)]
            struct Export {
                flags: u32,
                fd: i32,
            }
            let mut export = Export { flags: 1, fd: -1 };
            assert_eq!(
                unsafe {
                    libc::ioctl(
                        d.objects[0].fd.as_raw_fd(),
                        libc::_IOWR::<Export>(b'b'.into(), 2),
                        &mut export,
                    )
                },
                0
            );
            f.acquire_sync = OwnedAcquireSync::SyncFile(unsafe { OwnedFd::from_raw_fd(export.fd) });
            (import(f, fmt, &quota).unwrap().unwrap(), expected)
        });
        let (mut f, fmt, _) = probe::fixture(&dev, layout::NV12).unwrap();
        f.acquire_sync =
            OwnedAcquireSync::SyncFile(std::fs::File::open("/dev/null").unwrap().into());
        assert!(import(f, fmt, &quota).is_err());
        let (f, fmt, _) = probe::fixture(&dev, layout::NV12).unwrap();
        assert!(import(f, fmt, &Storage::with_limits(0, 0, 512).media).is_err());
        let snapshot = imgs.last().unwrap().0.clone();
        for (im, expected) in imgs {
            assert_eq!(im.peek_pixels().unwrap().bytes().unwrap(), expected);
        }
        assert_eq!(quota.bytes().0, 256 + 8);
        snapshot
    }
}
// A memfd exercises descriptor and format validation, NOT device import.
fn description() -> (video_interop::OwnedFrame, video_interop::Format) {
    use rustix::fs::{MemfdFlags, memfd_create};
    use video_interop::*;
    let fd = memfd_create(c"linear-contract", MemfdFlags::CLOEXEC).unwrap();
    rustix::fs::ftruncate(&fd, 32).unwrap();
    let fourcc = layout::NV12;
    (
        OwnedFrame {
            coded_width: 4,
            coded_height: 4,
            visible_rect: Rect {
                x: 1,
                y: 1,
                width: 3,
                height: 2,
            },
            storage: OwnedStorage::DmaBuf(OwnedDescriptor {
                version: 1,
                objects: vec![OwnedObject {
                    fd,
                    size: 32,
                    modifier: Modifier::linear(),
                }],
                layers: vec![Layer {
                    fourcc,
                    planes: vec![
                        Plane {
                            object_index: 0,
                            offset: 0,
                            pitch: 4,
                        },
                        Plane {
                            object_index: 0,
                            offset: 16,
                            pitch: 4,
                        },
                    ],
                }],
            }),
            acquire_sync: OwnedAcquireSync::Implicit,
        },
        Format {
            width: 4,
            height: 4,
            storage: StorageFormat::DmaBuf(DmaBufFormat {
                fourcc,
                modifier: ModifierPolicy::PerBuffer,
            }),
            framerate: None,
            alpha_mode: AlphaMode::Opaque,
            interlace_mode: InterlaceMode::Progressive,
            pixel_aspect_ratio: (1, 1),
            acquire_sync: AcquireSyncPolicy::PerFrame,
            colorimetry: Colorimetry {
                primaries: Primaries::Bt709,
                transfer: Transfer::Bt709,
                matrix: Matrix::Bt709,
                range: ColorRange::Limited,
                chroma_location: ChromaLocation::Center,
            },
        },
    )
}
#[test]
fn tiled_ab24_requires_matching_stream_and_direct_reader() {
    use video_interop::*;
    let validate = |direct, policy| {
        let (mut f, mut fmt) = description();
        let OwnedStorage::DmaBuf(d) = &mut f.storage else {
            unreachable!()
        };
        let fourcc = u32::from_le_bytes(*b"AB24");
        d.objects[0].modifier = Modifier::Explicit(42);
        d.layers[0].fourcc = fourcc;
        d.layers[0].planes.truncate(1);
        d.layers[0].planes[0].pitch = 8;
        f.coded_width = 2;
        f.visible_rect.width = 1;
        fmt.width = 2;
        fmt.alpha_mode = AlphaMode::Premultiplied;
        fmt.colorimetry = Colorimetry::default();
        fmt.storage = StorageFormat::DmaBuf(DmaBufFormat {
            fourcc,
            modifier: policy,
        });
        Input::validate(f, Some(fmt), direct)
    };
    assert!(validate(false, ModifierPolicy::Explicit(42)).is_err());
    assert!(validate(false, ModifierPolicy::PerBuffer).is_err());
    assert!(validate(true, ModifierPolicy::Explicit(0)).is_err());
    assert!(validate(true, ModifierPolicy::Explicit(42)).is_ok());
    assert!(validate(true, ModifierPolicy::PerBuffer).is_ok());
}

#[test]
fn linear_contract_checks_the_entire_object_and_stream_even_for_a_crop() {
    use video_interop::*;
    let (f, fmt) = description();
    let v = Input::new(f, Some(fmt)).unwrap();
    assert_eq!(
        v.uv_crop(),
        Rect {
            x: 0,
            y: 0,
            width: 2,
            height: 2
        }
    );
    for i in 0..10 {
        let (mut f, mut fmt) = description();
        let OwnedStorage::DmaBuf(d) = &mut f.storage else {
            unreachable!()
        };
        let uv = &mut d.layers[0].planes[1];
        match i {
            0 => uv.pitch = 2,
            1 => uv.offset = 12,
            2 => uv.offset = 30,
            3 => uv.object_index = 1,
            4 => d.objects[0].size += 1,
            5 => d.objects[0].modifier = Modifier::Implicit,
            6 => fmt.colorimetry.range = ColorRange::Unspecified,
            7 => fmt.acquire_sync = AcquireSyncPolicy::SyncFile,
            8 => f.visible_rect.x = u32::MAX,
            _ => fmt.alpha_mode = AlphaMode::Straight,
        };
        assert!(Input::new(f, Some(fmt)).is_err(), "case {i}");
    }
}
#[test]
fn closed_reader_returns_quota_and_keeps_caller_ownership() {
    let port = Port {
        mail: Default::default(),
        formats: vec![layout::NV12],
    };
    port.mail.close();
    let r = Mutex::new(Registry::default());
    r.lock().unwrap().activate(&["a"]);
    let quota = crate::tree::storage::Storage::with_limits(0, 0, 4096).media;
    let (f, fmt) = description();
    assert_eq!(
        port.import("a", 1, &r, f, Some(fmt), &quota).err(),
        Some("DMA-BUF reader stopped".into())
    );
    assert_eq!(quota.bytes().0, 0);
}
/// Pass a real buffer to a separate BEAM without adding a test NIF to the
/// shipped library. Only the child inherits this descriptor across exec.
#[test]
#[cfg(feature = "opengl")]
#[ignore = "requires explicit render node, private Wayland compositor and matched test NIF"]
fn private_wayland_dmabuf_session() {
    use std::{
        fs::OpenOptions,
        os::{fd::AsRawFd, unix::process::CommandExt},
        process::Command,
    };
    use video_interop::OwnedStorage;
    assert!(std::env::var_os("WAYLAND_DISPLAY").is_some());
    let path = std::env::var("EMERGE_DRM_TEST_RENDER_NODE").unwrap();
    let dev = gbm::Device::new(
        OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .unwrap(),
    )
    .unwrap();
    let (f, _, _) = probe::fixture(&dev, layout::NV12).unwrap();
    let OwnedStorage::DmaBuf(d) = f.storage else {
        unreachable!()
    };
    let o = &d.objects[0];
    let fd = o.fd.as_raw_fd();
    let planes = &d.layers[0].planes;
    let mut cmd = Command::new("mix");
    cmd.current_dir("../..")
        .env("MIX_ENV", "test")
        .args([
            "run",
            "--no-compile",
            "plans/checkpoints/video/borrowed_wayland.exs",
        ])
        .args([
            fd.to_string(),
            o.size.to_string(),
            planes[0].pitch.to_string(),
            planes[0].offset.to_string(),
            planes[1].offset.to_string(),
        ]);
    unsafe {
        cmd.pre_exec(move || {
            if libc::fcntl(fd, libc::F_SETFD, 0) < 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        })
    };
    assert!(cmd.status().unwrap().success());
}
#[cfg(any(feature = "opengl", all(feature = "wayland", feature = "vulkan")))]
#[test]
fn decoder_layout_accepts_left_siting_but_never_infers_modifier() {
    use video_interop::*;
    fn tiled() -> (OwnedFrame, Format) {
        let (mut f, mut fmt) = description();
        let OwnedStorage::DmaBuf(d) = &mut f.storage else {
            unreachable!()
        };
        let StorageFormat::DmaBuf(sf) = &mut fmt.storage else {
            unreachable!()
        };
        d.objects[0].modifier = Modifier::Explicit(42);
        sf.modifier = ModifierPolicy::Explicit(42);
        fmt.colorimetry.chroma_location = ChromaLocation::Left;
        (f, fmt)
    }
    let (f, fmt) = tiled();
    assert!(Input::validate(f, Some(fmt), false).is_err());
    let (f, fmt) = tiled();
    let input = Input::validate(f, Some(fmt), true).unwrap();
    assert!(input.chroma.unwrap().left);
    assert_eq!(input.modifier, 42);
    let (f, mut fmt) = tiled();
    let StorageFormat::DmaBuf(sf) = &mut fmt.storage else {
        unreachable!()
    };
    sf.modifier = ModifierPolicy::Explicit(0);
    assert!(Input::validate(f, Some(fmt), true).is_err());
}

#[test]
fn target_turns_coalesce_without_evicting_peers_and_close_drains_only_current_read() {
    const WAIT: std::time::Duration = std::time::Duration::from_secs(3);
    let (active, started) = bounded(1);
    let (release, gate) = bounded(1);
    let worker = Worker::start(move |lane| {
        lane.serve(vec![layout::NV12], |p| {
            active.send(p.crop.x).unwrap();
            gate.recv_timeout(WAIT).unwrap();
            Ok(vec![p.crop.x as u8])
        })
    })
    .unwrap();
    let inbox = crate::session::video::Inbox::default();
    assert!(inbox.prime.set(worker.port.clone()).is_ok());
    let reg = &inbox.registry;
    reg.lock().unwrap().activate(&["a", "b", "c"]);
    let take = |name| reg.lock().unwrap().ticket(name).unwrap();
    let [a0t, b0t, ct, a1t, b_slow, b_latest] = ["a", "b", "c", "a", "b", "b"].map(take);
    let submit = |name: &str, ticket, x| {
        let (reply, rx) = bounded(1);
        let (f, fmt) = description();
        let mut pixels = Input::new(f, Some(fmt)).unwrap();
        pixels.crop.x = x;
        let pixels = pixels.acquire().unwrap();
        worker
            .port
            .enqueue(reg, name, ticket, Job { pixels, reply })
            .unwrap();
        rx
    };
    let a0 = submit("a", a0t, 0);
    assert_eq!(started.recv_timeout(WAIT).unwrap(), 0);
    let b0 = submit("b", b0t, 0);
    let c = submit("c", ct, 3);
    let a1 = submit("a", a1t, 4);
    let b = submit("b", b_latest, 7);
    assert_eq!(b0.recv_timeout(WAIT).unwrap().unwrap(), None);
    {
        let mut r = reg.lock().unwrap();
        let next = r.pose_for(&["b", "c"]);
        inbox.install(&mut r, Some(&next));
    }
    assert_eq!(a1.recv_timeout(WAIT).unwrap().unwrap(), None);
    reg.lock().unwrap().activate(&["a", "b", "c"]);
    assert_eq!(
        submit("a", a1t, 4).recv_timeout(WAIT).unwrap().unwrap(),
        None
    );
    let remount = submit("a", take("a"), 8);
    release.send(()).unwrap();
    assert_eq!(a0.recv_timeout(WAIT).unwrap().unwrap(), Some(vec![0]));
    assert_eq!(started.recv_timeout(WAIT).unwrap(), 7);
    assert_eq!(
        submit("b", b_slow, 5).recv_timeout(WAIT).unwrap().unwrap(),
        None
    ); // older fence signalled after dequeue
    release.send(()).unwrap();
    assert_eq!(b.recv_timeout(WAIT).unwrap().unwrap(), Some(vec![7]));
    assert_eq!(started.recv_timeout(WAIT).unwrap(), 3);
    worker.port.mail.close();
    assert!(remount.recv_timeout(WAIT).is_err());
    release.send(()).unwrap();
    drop(worker);
    assert_eq!(c.recv_timeout(WAIT).unwrap().unwrap(), Some(vec![3]));
}

#[test]
fn pinned_credit_refuses_before_enqueue_and_a_hard_limit_is_not_transient() {
    use crate::tree::storage::{LIMIT, Storage};
    let reg = Mutex::new(Registry::default());
    reg.lock().unwrap().activate(&["busy"]);
    let port = Port {
        mail: Default::default(),
        formats: vec![layout::NV12],
    };
    let import = |q| {
        let (f, fmt) = description();
        port.import("busy", 1, &reg, f, Some(fmt), q).err().unwrap()
    };
    let q = Storage::with_limits(0, 0, 1024).media;
    let pinned = [
        q.reserve_reader(512).unwrap(),
        q.reserve_reader(480).unwrap(),
    ];
    assert_eq!(import(&q), crate::session::video::Refusal::Busy);
    assert_eq!(q.bytes().0, 992);
    drop(pinned);
    assert_eq!(q.bytes().0, 0);
    let small = Storage::with_limits(0, 0, 128).media;
    assert_eq!(import(&small), LIMIT.into());
    assert_eq!(small.bytes().0, 0);
}
