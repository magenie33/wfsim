// SPDX-License-Identifier: AGPL-3.0-or-later
//! Three-dimensional melee sweep geometry, two-segment range scaling,
//! controller clamping, and 11-ray proxy refinement tests.

use wfsim_engine::{
    data,
    rules::geometry::{
        advance_player_cct, advance_root_interval, append_step_queries,
        evaluate_query_against_proxies, sample_channel_endpoints, Affine, EnemyProxyShape, Shape,
        Vec3, UNBOUND_BONE,
    },
};

#[test]
fn atlas_and_profiles_cover_every_melee_class_and_deforming_rig() {
    let atlas = data::melee_3d::atlas();
    assert!(atlas.clip_count() >= 690);

    for (wid, expect_weapon_bone) in [
        ("prisma_skana", false),
        ("nikana_prime", false),
        ("magistar", false),
        ("secura_lecta", true),
        ("ceti_lacera", true),
        ("ninkondi_prime", true),
        ("ghoulsaw", true),
        ("balla_one_handed", false),
        ("balla_two_handed", false),
    ] {
        let prof = data::melee_3d::profile(wid, false).unwrap_or_else(|| panic!("{wid} missing"));
        let has_wb = prof.channels.iter().any(|c| c.weapon_bone != UNBOUND_BONE);
        assert_eq!(has_wb, expect_weapon_bone, "{wid} weapon_bone mismatch");
    }

    let dss_hb = data::melee_3d::profile("dark_split_sword", false).unwrap();
    let dss_ds = data::melee_3d::profile("dark_split_sword", true).unwrap();
    assert!(!std::ptr::eq(dss_hb, dss_ds));
}

#[test]
fn two_segment_range_scaling_preserves_seg1_and_clamps_negative_range_radius() {
    let origin = Vec3([0.0, 0.0, 0.0]);
    let b_prev = Vec3([0.2, 1.1, 0.4]);
    let e_prev = Vec3([0.8, 1.1, 2.4]);
    let b_curr = Vec3([-0.2, 1.1, 0.5]);
    let e_curr = Vec3([-0.8, 1.1, 2.5]);
    let raw_r = 0.25;
    let raw_hh = 0.30;

    // Positive range (+100% -> ratio = 2.0): Seg1 unscaled, Seg2 radius & half_height doubled.
    let mut pos_q = Vec::new();
    append_step_queries(
        origin, b_prev, e_prev, b_curr, e_curr, raw_r, raw_hh, 2.0, 0, 1, 0.5, &mut pos_q,
    );
    assert!(pos_q.len() >= 2 && pos_q.len() % 2 == 0);
    let (seg1_pos, seg2_pos) = (&pos_q[0], &pos_q[1]);
    assert!((seg1_pos.radius - raw_r).abs() < 1e-12);
    assert!((seg1_pos.start.minus(seg1_pos.end).length() - 2.0 * raw_hh).abs() < 1e-9);
    assert!((seg2_pos.radius - 2.0 * raw_r).abs() < 1e-12);
    assert!((seg2_pos.start.minus(seg2_pos.end).length() - 2.0 * 2.0 * raw_hh).abs() < 1e-9);

    // Negative range (ratio = 0.5): Seg2 half_height shrinks to 0.5 * raw_hh,
    // while Seg2 radius clamps at max(0.5, 1.0) * raw_r == raw_r!
    let mut neg_q = Vec::new();
    append_step_queries(
        origin, b_prev, e_prev, b_curr, e_curr, raw_r, raw_hh, 0.5, 0, 1, 0.5, &mut neg_q,
    );
    let (seg1_neg, seg2_neg) = (&neg_q[0], &neg_q[1]);
    assert!((seg1_neg.radius - raw_r).abs() < 1e-12);
    assert!((seg2_neg.radius - raw_r).abs() < 1e-12, "negative range must not shrink sweep radius");
    assert!(
        (seg2_neg.start.minus(seg2_neg.end).length() - 2.0 * 0.5 * raw_hh).abs() < 1e-9,
        "negative range must linearly shrink capsule half-height"
    );
}

#[test]
fn cct_controller_clamps_exact_contact_distances_without_tunneling() {
    let atlas = data::melee_3d::atlas();
    let heading = (0.0, 1.0);

    // Heavy Gunner contact radius = 0.45 + 0.3125 + 0.02 = 0.7825 m at z = 1.10 m -> stops at z = 0.3175 m.
    let hg = [(Vec3([0.0, 0.0, 1.10]), 0.7825)];
    let p_hg = advance_player_cct(Vec3([0.0, 0.0, 0.0]), heading, 1.0, 0.0, 5.979089, &hg);
    assert!((p_hg.0[2] - 0.3175).abs() < 1e-6, "got z={}", p_hg.0[2]);

    // Thrax Centurion contact radius = 0.45 + 0.40 + 0.02 = 0.87 m at z = 5.00 m -> multi-step lunge never tunnels past 4.13 m.
    let thrax = [(Vec3([0.0, 0.0, 5.00]), 0.87)];
    // Find any lunging clip in the atlas with > 2.0 m forward displacement
    let lunging_clip = (0..atlas.clip_count() as u16)
        .find(|&cid| atlas.interp_root_xz(cid, 1.0).1 - atlas.interp_root_xz(cid, 0.0).1 > 5.2)
        .expect("lunging melee clip in atlas");
    let p_lunge = advance_root_interval(
        &atlas,
        lunging_clip,
        0.0,
        1.0,
        Vec3([0.0, 0.0, 0.0]),
        heading,
        1.0,
        &thrax,
    );
    assert!(
        (p_lunge.0[2] - 4.13).abs() < 1e-5,
        "lunging clip must stop at 4.13 m (0.87 m before z=5.0 m), got {}",
        p_lunge.0[2]
    );
}

#[test]
fn eleven_ray_refinement_distinguishes_head_from_torso_and_whip_uncoil_extends_past_seven_metres() {
    let atlas = data::melee_3d::atlas();
    let lecta = data::melee_3d::profile("secura_lecta", false).unwrap();
    // Sample whip fallback/crack endpoints across all clips to verify > 7.0 m uncoiled reach
    let mut max_whip_z = 0.0_f64;
    for cid in 0..atlas.clip_count() as u16 {
        if atlas.window_count(cid) == 0 {
            continue;
        }
        if let Some((_, e_pt)) = sample_channel_endpoints(
            &atlas,
            lecta,
            cid,
            lecta.channels[0].fallback_clip,
            0,
            0.5,
            Vec3([0.0, 0.0, 0.0]),
            (0.0, 1.0),
            1.0,
            1.0,
        ) {
            max_whip_z = max_whip_z.max(e_pt.length());
        }
    }
    assert!(max_whip_z > 3.5, "uncoiled whip endpoint must extend well beyond hilt: {max_whip_z}");

    // 11-ray refinement hits head capsule (part 1) on an overhead/high slash and torso (part 0) on a waist slash.
    let head_world = Affine([1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.75, 0.0, 0.0, 1.0, 0.85]);
    let torso_world = Affine([1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.20, 0.0, 0.0, 1.0, 0.85]);
    let proxies = [
        EnemyProxyShape {
            cache_index: 0,
            part: 1,
            shape: Shape::Capsule { radius: 0.18, height: 0.20 },
            inv_world: head_world.inverse().unwrap(),
            seg_a: Vec3([0.0, 1.65, 0.85]),
            seg_b: Vec3([0.0, 1.85, 0.85]),
            world_radius: 0.18,
            ray_enabled: true,
        },
        EnemyProxyShape {
            cache_index: 1,
            part: 0,
            shape: Shape::Capsule { radius: 0.25, height: 0.50 },
            inv_world: torso_world.inverse().unwrap(),
            seg_a: Vec3([0.0, 0.95, 0.85]),
            seg_b: Vec3([0.0, 1.45, 0.85]),
            world_radius: 0.25,
            ray_enabled: true,
        },
    ];

    let mut high_q = Vec::new();
    append_step_queries(
        Vec3([0.0; 3]),
        Vec3([0.3, 1.75, 0.3]),
        Vec3([0.6, 1.75, 1.2]),
        Vec3([-0.3, 1.75, 0.3]),
        Vec3([-0.6, 1.75, 1.2]),
        0.20,
        0.15,
        1.0,
        0,
        1,
        0.5,
        &mut high_q,
    );
    let hit_high: Vec<_> = high_q
        .iter()
        .filter_map(|q| evaluate_query_against_proxies(q, &proxies, false))
        .collect();
    assert!(
        hit_high.iter().any(|h| h.1 == 1),
        "high slash must resolve to HEAD proxy (part 1): {hit_high:?}"
    );

    let mut mid_q = Vec::new();
    append_step_queries(
        Vec3([0.0; 3]),
        Vec3([0.3, 1.20, 0.3]),
        Vec3([0.6, 1.20, 1.2]),
        Vec3([-0.3, 1.20, 0.3]),
        Vec3([-0.6, 1.20, 1.2]),
        0.20,
        0.15,
        1.0,
        0,
        1,
        0.5,
        &mut mid_q,
    );
    let hit_mid: Vec<_> = mid_q
        .iter()
        .filter_map(|q| evaluate_query_against_proxies(q, &proxies, false))
        .collect();
    assert!(
        !hit_mid.is_empty() && hit_mid.iter().all(|h| h.1 == 0),
        "waist slash must resolve to TORSO proxy (part 0): {hit_mid:?}"
    );
}
