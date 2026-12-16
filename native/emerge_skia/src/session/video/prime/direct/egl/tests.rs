use super::*;

#[cfg(feature = "vulkan")]
#[test]
#[ignore = "requires explicit render node with Vulkan tiled export and EGL texture import"]
fn tiled_prime_egl_import() {
    let node = std::env::var("EMERGE_DRM_TEST_RENDER_NODE").unwrap();
    let stats = crate::session::stats::Collector::new(false, false, None);
    let mut gl = crate::session::egl::Gl::open(&node, &stats)
        .unwrap()
        .unwrap();
    let dev = Device::new(gl.display()).unwrap();
    let formats = dev.qualify(Path::new(&node), &mut gl.ctx).unwrap();
    for tiled in [false, true] {
        assert!(formats.iter().any(|(fmt, r)| *fmt == super::super::AB24
            && matches!(r,super::super::Recipe::Gl(r) if (r.modifier!=0)==tiled)));
    }
}

#[cfg(feature = "drm")]
impl Reader {
    pub fn check_gl(
        display: &Display,
        ctx: &mut gpu::DirectContext,
        node: &str,
    ) -> (
        Image,
        std::sync::Arc<crate::video_frames::Pose>,
        impl Sized + use<>,
    ) {
        use crate::{
            session::frame::input::bitmap,
            tree::storage::Storage,
            video_frames::{Frame, GpuFrame, Registry},
        };
        let d = Device::new(display).unwrap();
        let formats = d.qualify(Path::new(node), ctx).unwrap();
        for (f, n) in super::super::FORMATS {
            assert!(
                formats.iter().any(|(fmt, r)| *fmt == f
                    && matches!(r, super::super::Recipe::Gl(r) if r.modifier == 0)),
                "missing direct linear {n}"
            );
        }
        let dev = gbm::Device::new(
            std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(node)
                .unwrap(),
        )
        .unwrap();
        let recipe = Recipe {
            modifier: 0,
            max: d.max,
        };
        for (alpha, expected) in [
            (AlphaMode::Opaque, [17, 59, 101, 255]),
            (AlphaMode::Premultiplied, [17, 59, 101, 128]),
            (AlphaMode::Straight, [9, 30, 51, 128]),
        ] {
            let (f, mut fmt, _) = probe::fixture(&dev, super::super::AB24).unwrap();
            fmt.alpha_mode = alpha;
            let p = Input::new(f, Some(fmt)).unwrap().acquire().unwrap();
            let s = d.bind(ctx, &p, recipe).unwrap();
            let px = probe_pixels(ctx, &s.picture, p.len).unwrap();
            assert_eq!(px[..4], expected, "{alpha:?}");
        }
        // Keep a real producer and its GL names alive while comparing the
        // retained draw and scanout buffer with an independent CPU fixture.
        let (f, fmt, expected) = probe::fixture(&dev, NV12).unwrap();
        let p = Input::new(f, Some(fmt)).unwrap().acquire().unwrap();
        let source = d.bind(ctx, &p, recipe).unwrap();
        let q = Storage::with_limits(0, 0, 1 << 22).media;
        let bitmap = bitmap(2, 1, expected, q.reserve_reader(264).unwrap()).unwrap();
        let mut registry = Registry::default();
        registry.activate(&["v"]);
        let ticket = registry.ticket("v").unwrap();
        let frame = GpuFrame {
            draws: 0.into(),
            picture: std::sync::Mutex::new(Some(source.picture.clone())),
            _grant: q.reserve_reader(retention_bytes((2, 1)).unwrap()).unwrap(),
        };
        assert!(registry.replace("v", ticket, Frame::External(std::sync::Arc::new(frame))));
        (bitmap, registry.snapshot(), (source, p))
    }
}

// Exercise the exact production shader and draw transform even in CI without
// EGL hardware. These synthetic child images are not evidence of DMA-BUF import.
#[test]
fn scaled_nv12_crop_clamps_luma_and_chroma_before_sampling() {
    fn plane(w: i32, h: i32, sample: impl Fn(usize) -> [u8; 4]) -> Image {
        let data: Vec<_> = (0..(w * h) as usize).flat_map(sample).collect();
        skia_safe::images::raster_from_data(
            &skia_safe::ImageInfo::new((w, h), ColorType::RGBA8888, AlphaType::Opaque, None),
            Data::new_copy(&data),
            w as usize * 4,
        )
        .unwrap()
    }
    let y = plane(8, 4, |i| {
        if i < 16 && (2..6).contains(&(i % 8)) {
            [63, 0, 0, 255]
        } else {
            [235, 0, 0, 255]
        }
    });
    let uv = plane(4, 2, |i| {
        if i == 1 || i == 2 {
            [102, 240, 0, 255]
        } else {
            [240, 16, 0, 255]
        }
    });
    let crop = Rect::from_xywh(2., 0., 4., 2.);
    let effect = RuntimeEffect::make_for_shader(include_str!("../nv12.sksl"), None).unwrap();
    let pic = nv12_picture(&effect, y, uv, crop, true, true, 42).unwrap();
    let mut target = skia_safe::surfaces::raster_n32_premul((11, 6)).unwrap();
    target.canvas().clear(skia_safe::Color::BLUE);
    pic.draw(
        target.canvas(),
        crop,
        Rect::from_xywh(1., 1., 9., 4.),
        skia_safe::Paint::default(),
    );
    let mut bytes = [0; 11 * 6 * 4];
    let info = skia_safe::ImageInfo::new((11, 6), ColorType::RGBA8888, AlphaType::Premul, None);
    assert!(target.read_pixels(&info, &mut bytes, 44, (0, 0)));
    for (i, p) in bytes.as_chunks::<4>().0.iter().enumerate() {
        if (1..10).contains(&(i % 11)) && (1..5).contains(&(i / 11)) {
            assert!(
                p[0] >= 254 && p[1] <= 3 && p[2] <= 1 && p[3] == 255,
                "{i} {p:?}"
            );
        } else {
            assert_eq!(*p, [0, 0, 255, 255]);
        }
    }
}
