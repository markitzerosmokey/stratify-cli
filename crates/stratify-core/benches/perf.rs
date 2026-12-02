use std::hint::black_box;
use std::time::Instant;
use stratify_core::registry;
use stratify_core::scores::{chadsvasc, heart, meld};
use stratify_core::{
    Albumin, Bilirubin, ChadsVascVariant, Creatinine, HeartVariant, Meld3Variant, MeldNaVariant,
    Sex, Sodium,
};

fn bench<F: FnMut()>(name: &str, iters: u64, mut f: F) {
    let warmup = (iters / 20).max(16);
    for _ in 0..warmup {
        f();
    }
    let start = Instant::now();
    for _ in 0..iters {
        f();
    }
    let elapsed = start.elapsed();
    #[allow(clippy::cast_precision_loss)]
    let ns_per_op = elapsed.as_nanos() as f64 / iters as f64;
    #[allow(clippy::cast_precision_loss)]
    let ops_per_sec = iters as f64 / elapsed.as_secs_f64();
    println!("{name:40}: {ns_per_op:9.1} ns/op  ({ops_per_sec:12.0} ops/s)");
}

fn main() {
    bench_scores();
    bench_registry();
}

fn bench_scores() {
    let chads_in = chadsvasc::ChadsVascInput {
        variant: ChadsVascVariant::ChadsVasc,
        age: 72,
        sex: Some(Sex::Female),
        chf: false,
        hypertension: true,
        diabetes: true,
        stroke_tia_thromboembolism: false,
        vascular_disease: false,
        valvular_af: false,
        hcm_or_amyloidosis: false,
    };
    let heart_in = heart::HeartInput {
        variant: HeartVariant::HeartPathway,
        history: heart::HistorySuspicion::ModeratelySuspicious,
        ecg: heart::EcgFinding::NonSpecificRepolarization,
        age: 58,
        risk_factors: 2,
        atherosclerotic_disease: false,
        troponin: heart::TroponinLevel::Normal,
        stemi: false,
    };
    let meld_na_in = meld::MeldNaInput {
        variant: MeldNaVariant::MeldNa,
        age: 58,
        bilirubin: Bilirubin::mg_dl(4.0),
        inr: 2.0,
        creatinine: Creatinine::mg_dl(1.2),
        sodium: Some(Sodium::meq_l(128.0)),
        dialysis: true,
        anticoagulated: false,
    };
    let meld3_us = meld::Meld3Input {
        variant: Meld3Variant::WithAlbumin,
        age: 54,
        age_at_registration: 54,
        sex: Sex::Female,
        bilirubin: Bilirubin::mg_dl(2.4),
        inr: 1.6,
        creatinine: Creatinine::mg_dl(1.8),
        sodium: Sodium::meq_l(131.0),
        albumin: Some(Albumin::g_dl(2.8)),
        dialysis: false,
        anticoagulated: false,
    };
    let meld3_si = meld::Meld3Input {
        variant: Meld3Variant::WithAlbumin,
        age: 54,
        age_at_registration: 54,
        sex: Sex::Female,
        bilirubin: Bilirubin::umol_l(41.05),
        inr: 1.6,
        creatinine: Creatinine::umol_l(159.12),
        sodium: Sodium::mmol_l(131.0),
        albumin: Some(Albumin::g_l(28.0)),
        dialysis: false,
        anticoagulated: false,
    };

    bench("core::chadsvasc::calculate", 500_000, || {
        let _ = black_box(chadsvasc::calculate(black_box(&chads_in)));
    });
    bench("core::chadsvasc::calculate_compact", 5_000_000, || {
        let _ = black_box(chadsvasc::calculate_compact(black_box(&chads_in)));
    });
    bench("core::heart::calculate", 500_000, || {
        let _ = black_box(heart::calculate(black_box(&heart_in)));
    });
    bench("core::heart::calculate_compact", 5_000_000, || {
        let _ = black_box(heart::calculate_compact(black_box(&heart_in)));
    });
    bench("core::meld::calculate_meld_na", 300_000, || {
        let _ = black_box(meld::calculate_meld_na(black_box(&meld_na_in)));
    });
    bench("core::meld::calculate_meld_na_compact", 2_000_000, || {
        let _ = black_box(meld::calculate_meld_na_compact(black_box(&meld_na_in)));
    });
    bench("core::meld::calculate_meld3 (US)", 300_000, || {
        let _ = black_box(meld::calculate_meld3(black_box(&meld3_us)));
    });
    bench("core::meld::calculate_meld3 (SI)", 300_000, || {
        let _ = black_box(meld::calculate_meld3(black_box(&meld3_si)));
    });
    bench("core::meld::calc_meld3_compact (US)", 5_000_000, || {
        let _ = black_box(meld::calculate_meld3_compact(black_box(&meld3_us)));
    });
    bench("core::meld::calc_meld3_compact (SI)", 5_000_000, || {
        let _ = black_box(meld::calculate_meld3_compact(black_box(&meld3_si)));
    });
}

fn bench_registry() {
    let meld3_json = r#"{"variant":"with_albumin","age":54,"age_at_registration":54,"sex":"female","bilirubin":{"value":41.05,"unit":"umol/L"},"inr":1.6,"creatinine":{"value":159.12,"unit":"umol/L"},"sodium":{"value":131.0,"unit":"mmol/L"},"albumin":{"value":28.0,"unit":"g/L"},"dialysis":false,"anticoagulated":false}"#;

    bench("core::registry::calc_from_json_str", 200_000, || {
        let _ = black_box(registry::calculate_from_json_str(
            "meld3",
            black_box(meld3_json),
        ));
    });
    bench("core::registry::calc_compact_json_str", 500_000, || {
        let _ = black_box(registry::calculate_compact_from_json_str(
            "meld3",
            black_box(meld3_json),
        ));
    });
    bench("core::registry::input_schema_ref", 5_000_000, || {
        let _ = black_box(registry::input_schema_ref("meld3"));
    });
}
