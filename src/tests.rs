use crate::config::Scores;
use crate::math::{Level, fractal_de, fractal_np};
use glam::Vec3;

/// Os shaders são montados por concatenação em runtime: valida cada combinação sem precisar de GPU.
#[test]
fn shaders_compile() {
    let math = include_str!("../shaders/fractal_math.wgsl");
    let gi = |body: &str| {
        format!(
            "{math}\n{}\n{body}",
            include_str!("../shaders/gi_common.wgsl")
        )
    };
    let sources = [
        ("gi_trace", gi(include_str!("../shaders/gi_trace.wgsl"))),
        (
            "gi_temporal",
            gi(include_str!("../shaders/gi_temporal.wgsl")),
        ),
        ("gi_atrous", gi(include_str!("../shaders/gi_atrous.wgsl"))),
        (
            "coarse_depth",
            format!("{math}\n{}", include_str!("../shaders/coarse_depth.wgsl")),
        ),
        (
            "raymarch",
            format!("{math}\n{}", include_str!("../shaders/raymarch.wgsl")),
        ),
        (
            "post_blit",
            include_str!("../shaders/post_blit.wgsl").to_string(),
        ),
    ];
    for (name, src) in sources {
        let module = naga::front::wgsl::parse_str(&src)
            .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(&src)));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{name}: {e:?}"));
    }
}

/// O ponto mais próximo (usado na colisão) deve estar exatamente à distância que o DE estima.
#[test]
fn nearest_point_matches_distance_estimate() {
    let params = Level::fallback_level_1().params;
    let mut checked = 0;
    for i in 0..200 {
        let t = i as f32;
        let p = Vec3::new(
            (t * 0.37).sin() * 3.0,
            2.0 + (t * 0.71).cos(),
            (t * 0.53).sin() * 3.0,
        );
        let de = fractal_de(p, &params);
        if de <= 1e-3 {
            continue;
        }
        let dist = p.distance(fractal_np(p, &params));
        assert!(
            (dist - de).abs() <= 1e-3 * de.max(1.0),
            "p={p} de={de} np_dist={dist}"
        );
        checked += 1;
    }
    assert!(checked > 50);
}

#[test]
fn scores_keep_only_best_time() {
    let mut s = Scores::default();
    assert!(s.update(0, 500));
    assert!(!s.update(0, 600));
    assert!(s.update(0, 400));
    assert_eq!(s.get(0), Some(400));
    assert!(s.has_unlocked(1) && !s.has_unlocked(2));
}

#[test]
fn format_ticks_mm_ss_ff() {
    assert_eq!(Scores::format_ticks(0), "00:00:00");
    assert_eq!(Scores::format_ticks(60 * 61 + 5), "01:01:05");
}
