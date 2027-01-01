use crate::i18n::tr;
use crate::effect_echo_cancell::EchoCanncellFx;
use oxiaudio_dsp::{biquad, BiquadFilter, Compressor, DeEsser, Expander, NoiseGate};
use gtk::prelude::*;
use gtk::*;
use std::boxed::Box as HeapBox;
use std::collections::{VecDeque, BTreeMap};
use nnnoiseless::DenoiseState;
use crate::config::EffectConfig;

pub const SAMPLE_RATE: u32 = 48_000;

// ───────────────────────────── Hilfs funktion ─────────────────────────────

fn add_spin_all(parent: &gtk::Box, label: &str, min: f64, max: f64, step: f64, value: f64, param: impl Into<String>, send: ParamSender, ) -> (gtk::Box, gtk::SpinButton){
    let param = param.into();
    let row = gtk::Box::new(Orientation::Horizontal, 10);
    row.append(&gtk::Label::new(Some(label)));

    let spin = gtk::SpinButton::with_range(min, max, step);
    spin.set_value(value);
    spin.connect_value_changed(move |s| {
        send(&param, s.value() as f32);
    });

    row.append(&spin);
    parent.append(&row);

    (row, spin)
}

fn add_spin(parent: &gtk::Box, label: &str, min: f64, max: f64, step: f64, value: f64, param: impl Into<String>, send: ParamSender, ) -> gtk::Box{
    let (row, spin) = add_spin_all(parent, label, min, max, step, value, param, send);

    row
}

// ───────────────────────────── Trait & Kette ─────────────────────────────

pub type ParamSender = std::rc::Rc<dyn Fn(&str, f32)>;

pub trait Effect: Send + 'static {
    fn process(&mut self, samples: &mut [f32]);

    fn configGUI(&self, send: ParamSender) -> gtk::Box;

    fn set_param(&mut self, _param: String, _value: f32) {}

    fn extract_config_sav(&self) -> EffectConfig;

    fn load_config_saf(&mut self, sav: EffectConfig) {
        for (param, value) in sav.params {
            self.set_param(param, value);
        }
    }


    fn new() -> Self
    where
        Self: Sized;


    fn kind() -> &'static String
    where
        Self: Sized;

    fn name() -> &'static String
    where
        Self: Sized;

    fn description() -> &'static String
    where
        Self: Sized;

    fn category() -> &'static String
    where
        Self: Sized;
}

pub type EffectId = u64;

pub struct EffectChain {
    effects: Vec<Slot>,
    enabled: bool,
}

struct Slot {
    id: EffectId,
    enabled: bool,
    fx: HeapBox<dyn Effect>
}

impl Default for EffectChain {
    fn default() -> Self {
        Self { effects: Vec::new(), enabled: true }
    }
}

pub struct EffectDescriptor {
    pub kind: &'static String,
    pub name: &'static String,
    pub description: &'static String,
    pub category: &'static String,
    pub constructor: fn() -> HeapBox<dyn Effect>,
}

pub fn available_effects() -> Vec<EffectDescriptor> {
    vec![
        EffectDescriptor {
            kind: Gain::kind(),
            name: Gain::name(),
            description: Gain::description(),
            category: Gain::category(),
            constructor: || HeapBox::new(Gain::new()),
        },
        EffectDescriptor {
            kind: MultibandFx::kind(),
            name: MultibandFx::name(),
            description: MultibandFx::description(),
            category: MultibandFx::category(),
            constructor: || HeapBox::new(MultibandFx::new()),
        },
        EffectDescriptor {
            kind: DeEsserFx::kind(),
            name: DeEsserFx::name(),
            description: DeEsserFx::description(),
            category: DeEsserFx::category(),
            constructor: || HeapBox::new(DeEsserFx::new()),
        },
        EffectDescriptor {
            kind: GateFx::kind(),
            name: GateFx::name(),
            description: GateFx::description(),
            category: GateFx::category(),
            constructor: || HeapBox::new(GateFx::new()),
        },
        EffectDescriptor {
            kind: ExpanderFx::kind(),
            name: ExpanderFx::name(),
            description: ExpanderFx::description(),
            category: ExpanderFx::category(),
            constructor: || HeapBox::new(ExpanderFx::new()),
        },
        EffectDescriptor {
            kind: CompressorFx::kind(),
            name: CompressorFx::name(),
            description: CompressorFx::description(),
            category: CompressorFx::category(),
            constructor: || HeapBox::new(CompressorFx::new()),
        },
        EffectDescriptor {
            kind: FilterFx::kind(),
            name: FilterFx::name(),
            description: FilterFx::description(),
            category: FilterFx::category(),
            constructor: || HeapBox::new(FilterFx::new()),
        },
        EffectDescriptor {
            kind: LimiterFx::kind(),
            name: LimiterFx::name(),
            description: LimiterFx::description(),
            category: LimiterFx::category(),
            constructor: || HeapBox::new(LimiterFx::new()),
        },
        EffectDescriptor {
            kind: DenoiseFx::kind(),
            name: DenoiseFx::name(),
            description: DenoiseFx::description(),
            category: DenoiseFx::category(),
            constructor: || HeapBox::new(DenoiseFx::new()),
        },
        EffectDescriptor {
            kind: EchoCanncellFx::kind(),
            name: EchoCanncellFx::name(),
            description: EchoCanncellFx::description(),
            category: EchoCanncellFx::category(),
            constructor: || HeapBox::new(EchoCanncellFx::new()),
        },
        EffectDescriptor {
            kind: BadMicFx::kind(),
            name: BadMicFx::name(),
            description: BadMicFx::description(),
            category: BadMicFx::category(),
            constructor: || HeapBox::new(BadMicFx::new()),
        },
    ]
    /* * TODO:
        ✔ Rauschunterdrückung RRNoise
        ✔ Echounterdrückung
        ✔ 3x Multiband zu nx Multiband
        ✔ Bad mic
        ✔ Standartwerte ersteuen durch die Variablen!!!!
    **/
}

impl EffectChain {
    pub fn add(&mut self, id: EffectId, fx: HeapBox<dyn Effect>) {
        self.effects.push(Slot { id, enabled: true, fx });
    }

    pub fn remove(&mut self, id: EffectId) {
        self.effects.retain(|s| s.id != id);
    }

    pub fn move_to(&mut self, id: EffectId, new_index: usize) {
        if let Some(from) = self.effects.iter().position(|s| s.id == id) {
            let slot = self.effects.remove(from);
            self.effects.insert(new_index.min(self.effects.len()), slot);
        }
    }

    pub fn set_slot_enabled(&mut self, id: EffectId, on: bool) {
        if let Some(s) = self.effects.iter_mut().find(|s| s.id == id) {
            s.enabled = on;
        }
    }

    pub fn set_param(&mut self, id: EffectId, p: String, v: f32) {
        if let Some(s) = self.effects.iter_mut().find(|s| s.id == id) {
            s.fx.set_param(p, v);
        }
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn extrect_config_save(&mut self) -> Vec<EffectConfig>{
        let mut savs = Vec::new();

        for s in self.effects.iter_mut() {
            let mut sav = s.fx.extract_config_sav();
            sav.enabled=s.enabled;
            savs.push(sav);
        }
        savs
    }

    pub fn process(&mut self, samples: &mut [f32]) {
        if !self.enabled {
            return;
        }
        for s in self.effects.iter_mut().filter(|s| s.enabled) {
            s.fx.process(samples);
        }
    }

}

// ───────────────────────────── Hilfsfunktionen ─────────────────────────────

#[inline]
fn db_to_lin(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

#[inline]
fn lin_to_db(x: f32) -> f32 {
    if x > 1e-10 { 20.0 * x.log10() } else { -200.0 }
}

fn time_coeff(ms: f32, sr: u32) -> f32 {
    if ms > 0.0 { (-1.0 / (ms * sr as f32 / 1000.0)).exp() } else { 0.0 }
}

#[inline]
fn smooth_gain(env: f32, target: f32, attack: f32, release: f32) -> f32 {
    if target < env {
        attack * env + (1.0 - attack) * target
    } else {
        release * env + (1.0 - release) * target
    }
}

#[inline]
fn compressor_gain_db(level_db: f32, threshold: f32, ratio: f32, knee: f32) -> f32 {
    let target = if knee <= 0.0 {
        if level_db < threshold { level_db } else { threshold + (level_db - threshold) / ratio }
    } else {
        let start = threshold - knee / 2.0;
        let end = threshold + knee / 2.0;
        if level_db < start {
            level_db
        } else if level_db > end {
            threshold + (level_db - threshold) / ratio
        } else {
            let t = (level_db - start) / knee;
            level_db + (1.0 / ratio - 1.0) * t * t * knee / 2.0
        }
    };
    target - level_db
}

// ───────────────────────────── Biquad / Filter ─────────────────────────────

#[derive(Clone)]
struct Biquad {
    c: BiquadFilter,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn new(c: BiquadFilter) -> Self {
        Self { c, z1: 0.0, z2: 0.0 }
    }

    #[inline]
    fn tick(&mut self, x: f32) -> f32 {
        let y = self.c.b0 * x + self.z1;
        self.z1 = self.c.b1 * x - self.c.a1 * y + self.z2;
        self.z2 = self.c.b2 * x - self.c.a2 * y;
        y
    }
}

pub struct Filter {
    sections: Vec<Biquad>,
}

impl Filter {
    fn process(&mut self, samples: &mut [f32]) {
        for s in samples.iter_mut() {
            *s = self.sections.iter_mut().fold(*s, |v, sec| sec.tick(v));
        }
    }
}

impl Filter {
    pub fn from_sections(sections: impl IntoIterator<Item = BiquadFilter>) -> Self {
        Self { sections: sections.into_iter().map(Biquad::new).collect() }
    }

    pub fn highpass(order: usize, hz: f32, sr: u32) -> Self {
        Self::from_sections(biquad::butterworth_highpass(order, hz, sr))
    }

    pub fn lowpass(order: usize, hz: f32, sr: u32) -> Self {
        Self::from_sections(biquad::butterworth_lowpass(order, hz, sr))
    }

    pub fn notch(hz: f32, q: f32, sr: u32) -> Self {
        Self::from_sections([BiquadFilter::notch(hz, q, sr)])
    }

    pub fn peaking(hz: f32, q: f32, gain_db: f32, sr: u32) -> Self {
        Self::from_sections([BiquadFilter::peaking_eq(hz, q, gain_db, sr)])
    }

    pub fn low_shelf(hz: f32, gain_db: f32, sr: u32) -> Self {
        Self::from_sections([BiquadFilter::low_shelf(hz, gain_db, sr)])
    }

    pub fn high_shelf(hz: f32, gain_db: f32, sr: u32) -> Self {
        Self::from_sections([BiquadFilter::high_shelf(hz, gain_db, sr)])
    }
}

pub struct FilterFx {
    filter: Filter,
    kind: u32,
    hz: f32,
    order: usize,
    q: f32,
    gain_db: f32,
}

impl FilterFx {
    fn rebuild(&mut self) {
        let (hz, q, g, sr) = (self.hz, self.q, self.gain_db, SAMPLE_RATE);
        let mut new = match self.kind {
            0 => Filter::highpass(self.order, hz, sr),
            1 => Filter::lowpass(self.order, hz, sr),
            2 => Filter::notch(hz, q, sr),
            3 => Filter::peaking(hz, q, g, sr),
            4 => Filter::low_shelf(hz, g, sr),
            _ => Filter::high_shelf(hz, g, sr),
        };
        for (n, o) in new.sections.iter_mut().zip(&self.filter.sections) {
            n.z1 = o.z1;
            n.z2 = o.z2;
        }
        self.filter = new;
    }
}

impl Effect for FilterFx {
    fn new() -> Self {
        Self {
            filter: Filter::highpass(2, 80.0, SAMPLE_RATE),
            kind: 0,
            hz: 80.0,
            order: 2,
            q: 1.0,
            gain_db: 0.0,
        }
    }

    fn process(&mut self, samples: &mut [f32]) {
        self.filter.process(samples);
    }

    fn set_param(&mut self, p: String, v: f32) {
        match p.as_str() {
            "kind" => self.kind = v as u32, // Index vom Selector
            "frequency" => self.hz = v.clamp(20.0, 20_000.0),
            "order" => self.order = v.clamp(2.0, 8.0) as usize,
            "q" => self.q = v.clamp(0.1, 30.0),
            "gain" => self.gain_db = v.clamp(-24.0, 24.0),
            _ => return,
        }
        self.rebuild();
    }

    fn configGUI(&self, send: ParamSender) -> gtk::Box {
        let filter_fx = gtk::Box::new(Orientation::Vertical, 10);

        let names = [tr("Highpass"), tr("Lowpass"), tr("Notch"), tr("Peaking"), tr("Low Shelf"), tr("High Shelf")];
        let refs: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
        let selector = gtk::DropDown::from_strings(&refs);
        filter_fx.append(&selector);
        selector.set_selected(self.kind.into());

        let frequency = add_spin(&filter_fx, &tr("Frequency (Hz)"), 20.0, 20000.0, 1.0, self.hz.into(), "frequency", send.clone());
        let order = add_spin(&filter_fx, &tr("Order"), 2.0, 8.0, 2.0, (self.order as f32).into(), "order", send.clone());
        let q = add_spin(&filter_fx, &tr("Q"), 0.1, 30.0, 0.1, self.q.into(), "q", send.clone());
        let gain = add_spin(&filter_fx, &tr("Gain (dB)"), -24.0, 24.0, 0.5, self.gain_db.into(), "gain", send.clone());

        selector.connect_selected_notify(move |d|{
            let kind = d.selected();
            send("kind", kind as f32);

            order.set_visible(matches!(kind, 0 | 1));   // Hochpass, Tiefpass
            q.set_visible(matches!(kind, 2 | 3));       // Notch, Peaking
            gain.set_visible(matches!(kind, 3 | 4 | 5)); // Peaking, Shelfs

        });

        filter_fx
    }

    fn extract_config_sav(&self) -> EffectConfig {
        EffectConfig {
            kind: Self::kind().into(),
            enabled: true,
            params: vec![
                ("kind".into(), self.kind as f32),
                ("frequency".into(), self.hz),
                ("order".into(), self.order as f32),
                ("q".into(), self.q),
                ("gain".into(), self.gain_db),
            ],
        }
    }

    fn kind() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("FilterFx")))
    }

    fn name() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("Filter")))
    }

    fn description() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("")))
    }

    fn category() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("")))
    }
}
// ───────────────────────────── Kompressor / Limiter ─────────────────────────────

pub struct CompressorFx {
    p: Compressor,
    attack: f32,
    release: f32,
    makeup: f32,
    env: f32,
}

impl CompressorFx {
    pub fn create(p: Compressor, sr: u32) -> Self {
        Self {
            attack: time_coeff(p.attack_ms, sr),
            release: time_coeff(p.release_ms, sr),
            makeup: db_to_lin(p.makeup_gain_db),
            env: 0.0,
            p,
        }
    }

    #[inline]
    fn tick(&mut self, x: f32) -> f32 {
        let gain_db = compressor_gain_db(
            lin_to_db(x.abs()),
            self.p.threshold_db,
            self.p.ratio.max(1.0),
            self.p.knee_db,
        );
        self.env = smooth_gain(self.env, gain_db, self.attack, self.release);
        x * db_to_lin(self.env) * self.makeup
    }
}

impl Effect for CompressorFx {
    fn process(&mut self, samples: &mut [f32]) {
        for s in samples.iter_mut() {
            *s = self.tick(*s);
        }
    }
    fn new() -> Self {
        let mut p = Compressor::new(-18.0, 4.0, 10.0, 100.0);
        p.knee_db = 6.0;
        Self::create(p, SAMPLE_RATE)
    }

    fn set_param(&mut self, p: String, v: f32) {
        match p.as_str() {
            "threshold" => {
                self.p.threshold_db = v.clamp(-60.0, 0.0);
            }

            "ratio" => {
                self.p.ratio = v.clamp(1.0, 20.0);
            }

            "attack" => {
                self.p.attack_ms = v.clamp(0.1, 200.0);
                self.attack = time_coeff(self.p.attack_ms, SAMPLE_RATE);
            }

            "release" => {
                self.p.release_ms = v.clamp(10.0, 1000.0);
                self.release = time_coeff(self.p.release_ms, SAMPLE_RATE);
            }

            "knee" => {
                self.p.knee_db = v.clamp(0.0, 24.0);
            }

            "makeup_gain" => {
                self.p.makeup_gain_db = v.clamp(-12.0, 24.0);
                self.makeup = db_to_lin(self.p.makeup_gain_db);
            }

            _ => {}
        }
    }

    fn configGUI(&self, send: ParamSender) -> gtk::Box{
        let expander_fx = gtk::Box::new(Orientation::Vertical, 10);

        add_spin(&expander_fx, &tr("Threshold (dB)"), -60.0, 0.0, 0.5, self.p.threshold_db.into(), "threshold", send.clone());

        add_spin(&expander_fx, &tr("Ratio (:1)"), 1.0, 20.0, 0.1, self.p.ratio.into(), "ratio", send.clone());

        add_spin(&expander_fx, &tr("Attack (ms)"), 0.1, 200.0, 0.1, self.p.attack_ms.into(), "attack", send.clone());

        add_spin( &expander_fx, &tr("Release (ms)"), 10.0, 1000.0, 1.0, self.p.release_ms.into(), "release", send.clone());

        add_spin( &expander_fx, &tr("Knee (dB)"), 0.0, 24.0, 0.5, self.p.knee_db.into(), "knee", send.clone());

        add_spin(&expander_fx, &tr("Makeup Gain (dB)"), -12.0, 24.0, 0.5, self.p.makeup_gain_db.into(), "makeup_gain", send.clone());

        expander_fx
    }

    fn extract_config_sav(&self) -> EffectConfig {
        EffectConfig {
            kind: Self::kind().into(),
            enabled: true,
            params: vec![
                ("threshold".into(), self.p.threshold_db),
                ("ratio".into(), self.p.ratio),
                ("attack".into(), self.p.attack_ms),
                ("release".into(), self.p.release_ms),
                ("knee".into(), self.p.knee_db),
                ("makeup_gain".into(), self.p.makeup_gain_db),
            ],
        }
    }

    fn kind() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("CompressorFx")))
    }

    fn name() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("CompressorFx")))
    }

    fn description() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("")))
    }

    fn category() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("")))
    }
}

// ───────────────────────────── Expander ─────────────────────────────

pub struct ExpanderFx {
    p: Expander,
    sr: u32,
    attack: f32,
    release: f32,
    env: f32,
}

impl ExpanderFx {
    pub fn create(p: Expander, sr: u32) -> Self {
        Self {
            attack: time_coeff(p.attack_ms, sr),
            release: time_coeff(p.release_ms, sr),
            env: 0.0,
            sr,
            p,
        }
    }
}

impl Effect for ExpanderFx {
    fn process(&mut self, samples: &mut [f32]) {
        let ratio = self.p.ratio.max(1.0);
        for s in samples.iter_mut() {
            let x_db = lin_to_db(s.abs());
            let gain_db = if x_db >= self.p.threshold_db {
                0.0
            } else {
                ((x_db - self.p.threshold_db) * (ratio - 1.0)).max(self.p.range_db)
            };
            self.env = smooth_gain(self.env, gain_db, self.release, self.attack); // Release und attack Tauschen, da sinkende Flanke
            *s *= db_to_lin(self.env);
        }
    }

    fn set_param(&mut self, p: String, v: f32) {
        match p.as_str() {
            "threshold" => self.p.threshold_db = v,
            "ratio"     => self.p.ratio = v.max(1.0),
            "attack"    => {
                self.p.attack_ms = v;
                self.attack = time_coeff(v, self.sr);
            }
            "release"   => {
                self.p.release_ms = v;
                self.release = time_coeff(v, self.sr);
            }
            "range"     => self.p.range_db = v.min(0.0),
            _ => {}
        }
    }


    
    fn new() -> Self {
        Self::create(Expander::new(-40.0, 2.0, 5.0, 100.0), SAMPLE_RATE)
    }
    fn configGUI(&self, send: ParamSender) -> gtk::Box{
        let expander_fx = gtk::Box::new(Orientation::Vertical, 10);

        add_spin(&expander_fx, &tr("Threshold (dB)"), -80.0, 0.0, 0.5, self.p.threshold_db.into(), "threshold", send.clone());

        add_spin(&expander_fx, &tr("Ratio (x:1)"), 1.0, 10.0, 0.1, self.p.ratio.into(), "ratio", send.clone());

        add_spin(&expander_fx, &tr("Attack (ms)"), 0.1, 100.0, 0.5, self.p.attack_ms.into(), "attack", send.clone());

        add_spin(&expander_fx, &tr("Release (ms)"), 5.0, 1000.0, 1.0, self.p.release_ms.into(), "release", send.clone());

        add_spin(&expander_fx, &tr("Range (dB)"), -80.0, 0.0, 1.0, self.p.range_db.into(), "range", send.clone());

        expander_fx
    }

    fn extract_config_sav(&self) -> EffectConfig {
        EffectConfig {
            kind: Self::kind().into(),
            enabled: true,
            params: vec![
                ("threshold".into(), self.p.threshold_db),
                ("ratio".into(), self.p.ratio),
                ("attack".into(), self.p.attack_ms),
                ("release".into(), self.p.release_ms),
                ("range".into(), self.p.range_db),
            ],
        }
    }

    fn kind() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("ExpanderFx")))
    }

    fn name() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("ExpanderFX")))
    }

    fn description() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("")))
    }

    fn category() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("")))
    }
}

// ───────────────────────────── Noise Gate ─────────────────────────────
#[derive(Clone, Copy, PartialEq)]
enum GateState {
    Closed,
    Attack,
    Open,
    Hold,
    Release,
}

pub struct GateFx {
    threshold: f32,
    hysteresis: f32,
    floor: f32,
    attack_n: usize,
    hold_n: usize,
    release_n: usize,
    sample_rate: u32,
    state: GateState,
    counter: usize,
    gain: f32,
    env: f32,
    env_coeff: f32,
}

impl GateFx {
    pub fn create(p: NoiseGate, sr: u32) -> Self {
        let n = |ms: f32| {
            (ms * sr as f32 / 1000.0).max(1.0) as usize
        };

        let floor = db_to_lin(p.range_db);

        Self {
            threshold: if p.threshold_db <= -199.0 {
                0.0
            } else {
                db_to_lin(p.threshold_db)
            },

            hysteresis: 5.0,
            floor,

            attack_n: n(p.attack_ms),
            hold_n: n(p.hold_ms),
            release_n: n(p.release_ms),

            sample_rate: sr,

            state: GateState::Closed,
            counter: 0,
            gain: floor,

            env: 0.0,
            env_coeff: time_coeff(20.0, sr),
        }
    }

    #[inline]
    fn tick(&mut self, x: f32) -> f32 {
        use GateState::*;

        let open_threshold = self.threshold;
        let close_threshold =
            self.threshold * 10.0_f32.powf(-self.hysteresis / 20.0);

        self.env = x.abs().max(self.env * self.env_coeff);
        let level = self.env;

        let above_open = level >= open_threshold;
        let above_close = level >= close_threshold;

        let (state, counter) = match self.state {
            Closed => {
                if above_open {
                    (Attack, 0)
                } else {
                    (Closed, 0)
                }
            }

            Attack => {
                let c = self.counter + 1;

                if !above_close {
                    (Closed, 0)
                } else if c >= self.attack_n {
                    (Open, 0)
                } else {
                    (Attack, c)
                }
            }

            Open => {
                if above_close {
                    (Open, 0)
                } else {
                    (Hold, 0)
                }
            }

            Hold => {
                if above_close {
                    (Open, 0)
                } else {
                    let c = self.counter + 1;

                    if c >= self.hold_n {
                        (Release, 0)
                    } else {
                        (Hold, c)
                    }
                }
            }

            Release => {
                if above_close {
                    (Open, 0)
                } else {
                    let c = self.counter + 1;

                    if c >= self.release_n {
                        (Closed, 0)
                    } else {
                        (Release, c)
                    }
                }
            }
        };

        self.state = state;
        self.counter = counter;

        let target = match self.state {
            Closed => self.floor,
            Open | Hold => 1.0,
            Attack => self.floor + (1.0 - self.floor) * counter as f32 / self.attack_n as f32,
            Release => 1.0 - (1.0 - self.floor)  * counter as f32 / self.release_n as f32,
        };

        self.gain = self.gain * 0.9 + target * 0.1;

        x * self.gain
    }
}

impl Effect for GateFx {
    fn process(&mut self, samples: &mut [f32]) {
        for s in samples.iter_mut() {
            *s = self.tick(*s);
        }
    }

    fn new() -> Self {
        Self::create(NoiseGate::new(-50.0), SAMPLE_RATE)
    }

    fn set_param(&mut self, p: String, v: f32) {
        match p.as_str() {
            "threshold" => {
                self.threshold = db_to_lin(v);
            }

            "range" => {
                self.floor = db_to_lin(v);
            }

            "attack" => {
                self.attack_n = (v * self.sample_rate as f32 / 1000.0).max(1.0) as usize;
            }

            "hold" => {
                self.hold_n = (v * self.sample_rate as f32 / 1000.0).max(1.0) as usize;
            }

            "release" => {
                self.release_n = (v * self.sample_rate as f32 / 1000.0).max(1.0) as usize;
            }

            "hysteresis" => {
                self.hysteresis = v.clamp(0.0, 30.0);
            }

            _ => {}
        }
    }

    fn configGUI(&self, send: ParamSender) -> gtk::Box {
        let gate_fx = gtk::Box::new(Orientation::Vertical, 10);

        add_spin(&gate_fx, &tr("Threshold (dB)"), -60.0, 0.0, 0.5, lin_to_db(self.threshold as f32).into(),"threshold".to_string(), send.clone());

        add_spin(&gate_fx, &tr("Range (dB)"), -100.0, 0.0, 1.0, lin_to_db(self.floor as f32).into(), "range".to_string(), send.clone());

        add_spin(&gate_fx, &tr("Attack (ms)"), 0.1, 200.0, 0.5, (self.attack_n as f32 * 1000.0 / self.sample_rate as f32).into(), "attack".to_string(), send.clone());

        add_spin(&gate_fx, &tr("Hold (ms)"), 0.0, 1000.0, 1.0, (self.hold_n as f32 * 1000.0 / self.sample_rate as f32).into(), "hold".to_string(), send.clone());

        add_spin(&gate_fx, &tr("Release (ms)"), 5.0, 1000.0, 1.0, (self.release_n as f32 * 1000.0 / self.sample_rate as f32).into(), "release".to_string(), send.clone());

        add_spin(&gate_fx, &tr("Hysteresis (dB)"), 0.0, 30.0, 0.5, self.hysteresis.into(), "hysteresis".to_string(), send.clone());

        gate_fx
    }

    fn extract_config_sav(&self) -> EffectConfig {
        EffectConfig {
            kind: Self::kind().into(),
            enabled: true,
            params: vec![
                ("threshold".into(), lin_to_db(self.threshold)),
                ("range".into(), lin_to_db(self.floor)),
                ("attack".into(), self.attack_n as f32 * 1000.0 / self.sample_rate as f32),
                ("hold".into(), self.hold_n as f32 * 1000.0 / self.sample_rate as f32),
                ("release".into(), self.release_n as f32 * 1000.0 / self.sample_rate as f32),
                ("hysteresis".into(), self.hysteresis),
            ],
        }
    }

    fn kind() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("GateFx")))
    }

    fn name() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("GateFx")))
    }

    fn description() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("")))
    }

    fn category() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("")))
    }
}

// ───────────────────────────── De-Esser ─────────────────────────────

pub struct DeEsserFx {
    detect: Biquad,
    attack: f32,
    release: f32,
    threshold_db: f32,
    ratio: f32,
    env: f32,

    //Für config
    attack_ms:f32,
    release_ms:f32,
}

impl DeEsserFx {
    pub fn create(p: DeEsser) -> Self {
        let center = (p.low_freq * p.high_freq).sqrt();
        let q = center / (p.high_freq - p.low_freq).max(1.0);
        Self {
            detect: Biquad::new(BiquadFilter::bandpass(center, q, p.sample_rate)),
            attack: time_coeff(p.attack_ms, p.sample_rate),
            release: time_coeff(p.release_ms, p.sample_rate),
            threshold_db: p.threshold_db,
            ratio: p.ratio.max(1.0),
            env: 0.0,

            attack_ms: p.attack_ms,
            release_ms: p.release_ms,
        }
    }
}

impl Effect for DeEsserFx {
    fn process(&mut self, samples: &mut [f32]) {
        for s in samples.iter_mut() {
            let d = self.detect.tick(*s).abs();
            let coeff = if d > self.env { self.attack } else { self.release };
            self.env = coeff * self.env + (1.0 - coeff) * d;

            let level_db = if self.env > 1e-9 { 20.0 * self.env.log10() } else { -120.0 };
            let gain_db = if level_db > self.threshold_db {
                self.threshold_db + (level_db - self.threshold_db) / self.ratio - level_db
            } else {
                0.0
            };
            *s *= db_to_lin(gain_db);
        }
    }

    fn set_param(&mut self, p: String, v: f32) {
        if p == "threshold" { self.threshold_db = v }
        else if p == "ratio" { self.ratio = v }
        else if p == "attack" { self.attack = time_coeff(v, SAMPLE_RATE); self.attack_ms = v}
        else if p == "release" { self.release = time_coeff(v, SAMPLE_RATE); self.release_ms = v}
    }

    fn configGUI(&self, send: ParamSender) -> gtk::Box {
        let de_esser_fx = gtk::Box::new(Orientation::Vertical, 10);

        add_spin(&de_esser_fx, &tr("Threshold (dB)"), -60.0, 0.0, 0.5, self.threshold_db.into(), "threshold".to_string(), send.clone());

        add_spin(&de_esser_fx, &tr("Ratio (x:1)"), 1.0, 20.0, 0.5, self.ratio.into(), "ratio".to_string(), send.clone());

        add_spin(&de_esser_fx, &tr("Attack (ms)"), 0.1, 200.0, 0.5, self.attack_ms.into(), "attack".to_string(), send.clone());

        add_spin(&de_esser_fx, &tr("Release (ms)"), 5.0, 1000.0, 1.0, self.release_ms.into(), "release".to_string(), send.clone());

        de_esser_fx
    }

    fn extract_config_sav(&self) -> EffectConfig {
        EffectConfig {
            kind: Self::kind().into(),
            enabled: true,
            params: vec![
                ("threshold".into(), self.threshold_db),
                ("ratio".into(), self.ratio),
                ("attack".into(), self.attack_ms), 
                ("release".into(), self.release_ms),
            ],
        }
    }

    fn kind() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("DeEsserFx")))
    }

    fn new() -> Self {
        Self::create(DeEsser::new(-20.0, SAMPLE_RATE))
    }
    fn name() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("DeEsserFx")))
    }

    fn description() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("")))
    }

    fn category() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("")))
    }
}

// ───────────────────────────── Multiband-Kompressor ───────────────────────────── !!!!!!!!!!!!!!!!!!!!!!

struct Band {
    id: u32,
    start: f32,
    end: f32,
    filter: Biquad,
    comp: CompressorFx,
    gain: f32,
}

impl Band {
    fn new(id: u32) -> Self {
        let comp= CompressorFx::create(Compressor::new(-20.0, 3.0, 10.0, 100.0), SAMPLE_RATE);
        let filter = Biquad::new(BiquadFilter::bandpass(1414.0, 1.4, SAMPLE_RATE));
        let mut band =Self { id, start: 1000.0, end: 2000.0, filter, comp, gain: 1.0 };
        band.update_filter();
        band
    }

    fn update_filter(&mut self) {
        let center = (self.start * self.end).sqrt();
        let q = center / (self.end - self.start).max(1.0);
        let w = std::f32::consts::TAU * center /SAMPLE_RATE as f32;
        let alpha = w.sin() /(2.0 * q);
        let a0 = 1.0 + alpha;

        let c =&mut self.filter.c;
        c.b0 =alpha / a0;
        c.b1 =0.0;
        c.b2 =-alpha / a0;
        c.a1 =-2.0 * w.cos() / a0;
        c.a2 =(1.0 - alpha) / a0;
    }
}

#[derive(Default)]
pub struct MultibandFx {
    bands: Vec<Band>,
}

impl MultibandFx {
    fn frequen_band(band: &Band, send: ParamSender) -> (gtk::Expander, gtk::Button) {
        let id = band.id;
        let settings_box = gtk::Box::new(Orientation::Vertical, 10);

        let title = |start: f64, end: f64| format!("{} ({}Hz - {}Hz)", tr("Fequenzband"), start, end);

        let expander = gtk::Expander::new(Some(&title(band.start.into(), band.end.into())));
        expander.set_child(Some(&settings_box));

        let (_, start_spinn) = add_spin_all(&settings_box, &tr("Start Frequenz (Hz)"), 20.0, 1999.0, 10.0, band.start.into(), format!("start_{id}"), send.clone());

        let (_, end_spinn) = add_spin_all(&settings_box, &tr("End Frequenz (Hz)"), 1001.0, 20000.0, 10.0, band.end.into(), format!("end_{id}"), send.clone());

        add_spin(&settings_box, &tr("Threshold (dB)"), -60.0, 0.0, 0.5, band.comp.p.threshold_db.into(), format!("threshold_{id}"), send.clone());

        add_spin(&settings_box, &tr("Ratio (x:1)"), 1.0, 20.0, 0.5, band.comp.p.ratio.into(), format!("ratio_{id}"), send.clone());

        add_spin(&settings_box, &tr("Attack (ms)"), 0.1, 200.0, 0.5, band.comp.p.attack_ms.into(), format!("attack_{id}"), send.clone());

        add_spin(&settings_box, &tr("Release (ms)"), 10.0, 1000.0, 1.0, band.comp.p.release_ms.into(), format!("release_{id}"), send.clone());

        add_spin(&settings_box, &tr("Makeup Gain (dB)"), -12.0, 24.0, 1.0, band.comp.p.makeup_gain_db.into(), format!("makeup_{id}"), send.clone());

        add_spin(&settings_box, &tr("Band Gain (dB)"), -12.0, 12.0, 1.0, lin_to_db(band.gain).into(), format!("gain_{id}"), send);

        let remove_button = gtk::Button::with_label(&tr("Löschen"));
        settings_box.append(&remove_button);

        start_spinn.connect_value_changed({
            let end_spinn = end_spinn.downgrade();
            let the_thing_that_hoalds_everithing = expander.downgrade();
            move |s| {
                let (Some(end), Some(expander)) = (end_spinn.upgrade(), the_thing_that_hoalds_everithing.upgrade()) else { return };
                end.set_range(s.value() + 1.0, 20000.0);
                expander.set_label(Some(&title(s.value(), end.value())));
            }
        });

        end_spinn.connect_value_changed({
            let start_spinn = start_spinn.downgrade();
            let yet_a_nother_copy = expander.downgrade();
            move |e| {
                let (Some(start), Some(expander)) = (start_spinn.upgrade(), yet_a_nother_copy.upgrade()) else { return };
                start.set_range(20.0, e.value() - 1.0);
                expander.set_label(Some(&title(start.value(), e.value())));
            }
        });

        (expander, remove_button)
    }
    fn add_row(list: &gtk::ListBox, band: &Band, send: ParamSender) {
        let id = band.id;
        let (expander, remove_button) = Self::frequen_band(band, send.clone());

        let row = gtk::ListBoxRow::new();
        row.set_child(Some(&expander));
        list.append(&row);

        let (list, row) = (list.downgrade(), row.downgrade());
        remove_button.connect_clicked(move |_| {
            send(&format!("remov_{id}"), 0.0);
            if let (Some(list), Some(row)) = (list.upgrade(), row.upgrade()) {
                list.remove(&row);
            }
        });
    }
}

impl Effect for MultibandFx {
    fn new() -> Self {
        Self::default()
    }

    fn process(&mut self, samples: &mut [f32]) {
        for s in samples.iter_mut() {
            let x = *s;
            let mut out = x;
            for band in &mut self.bands {
                let b = band.filter.tick(x);
                out += band.comp.tick(b) * band.gain - b;
            }
            *s = out;
        }
    }

    fn set_param(&mut self, p: String, v: f32) {
        let Some((key, id)) = p.split_once('_') else { return };
        let Ok(id) = id.parse::<u32>() else { return };

        match key {
            "add" => self.bands.push(Band::new(id)),
            "remov" => self.bands.retain(|b| b.id != id),
            _ => {
                let Some(band) = self.bands.iter_mut().find(|b| b.id == id) else { return };
                match key {
                    "start" => { band.start = v; band.update_filter(); }
                    "end" => { band.end = v; band.update_filter(); }
                    "gain" => band.gain = db_to_lin(v),
                    "makeup" => band.comp.set_param("makeup_gain".into(), v),
                    "threshold" | "ratio" | "attack" | "release" => band.comp.set_param(key.into(), v),
                    _ => {}
                }
            }
        }
    }

    fn configGUI(&self, send: ParamSender) -> gtk::Box {
        let multiband_box = gtk::Box::new(Orientation::Vertical, 10);
        multiband_box.append(&gtk::Label::new(Some(&tr("Fequenzbänder"))));

        let scroller = gtk::ScrolledWindow::new();
        scroller.set_min_content_height(250);
        let list = gtk::ListBox::new();
        list.set_selection_mode(gtk::SelectionMode::None);
        scroller.set_child(Some(&list));

        let frame = gtk::Frame::new(None);
        frame.set_child(Some(&scroller));
        multiband_box.append(&frame);

        let add_button = gtk::Button::with_label(&tr("Frequenzband hinzufügen"));
        multiband_box.append(&add_button);

        let first_free = self.bands.iter().map(|b| b.id + 1).max().unwrap_or(0);
        let next_id = std::cell::Cell::new(first_free);

        for band in &self.bands {
            Self::add_row(&list, band, send.clone());
        }

        add_button.connect_clicked(move |_| {
            let id = next_id.get();
            next_id.set(id + 1);
            send(&format!("add_{id}"), 0.0);
            Self::add_row(&list, &Band::new(id), send.clone());
        });

        multiband_box
    }

    fn extract_config_sav(&self) -> EffectConfig {
        let mut params = Vec::new();
        for band in &self.bands {
            params.push((format!("start_{}", band.id), band.start));
            params.push((format!("end_{}", band.id), band.end));
            params.push((format!("gain_{}", band.id), lin_to_db(band.gain)));
            params.push((format!("threshold_{}", band.id), band.comp.p.threshold_db));
            params.push((format!("ratio_{}", band.id), band.comp.p.ratio));
            params.push((format!("attack_{}", band.id), band.comp.p.attack_ms));
            params.push((format!("release_{}", band.id), band.comp.p.release_ms));
            params.push((format!("makeup_{}", band.id), band.comp.p.makeup_gain_db));
        }
        EffectConfig {kind: Self::kind().into(), enabled: true, params }
    }

    fn load_config_saf(&mut self, sav: EffectConfig) {
        self.bands.clear();

        let mut bands: BTreeMap<u32, Vec<(String, f32)>> = BTreeMap::new();

        for (param, value) in sav.params {
            let Some((key, id)) = param.split_once('_') else {
                continue;
            };

            let Ok(id) = id.parse::<u32>() else {
                continue;
            };

            bands.entry(id).or_default().push((key.to_string(), value));
        }

        for (id, params) in bands {
            let mut band = Band::new(id);

            for (key, value) in params {
                match key.as_str() {
                    "start" => band.start = value,
                    "end" => band.end = value,
                    "gain" => band.gain = db_to_lin(value),
                    "makeup" => band.comp.set_param("makeup_gain".into(), value),
                    "threshold" | "ratio" | "attack" | "release" => {
                        band.comp.set_param(key.clone(), value);
                    }
                    _ => {}
                }
            }

            band.update_filter();
            self.bands.push(band);
        }
    }

    fn kind() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("MultibandFx")))
    }

    fn name() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("Multiband Fx")))
    }

    fn description() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("")))
    }

    fn category() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("")))
    }
}

// ───────────────────────────── Gain ─────────────────────────────

pub struct Gain(f32);

impl Gain {

}

impl Effect for Gain {
    fn process(&mut self, samples: &mut [f32]) {
        for s in samples.iter_mut() {
            *s *= self.0;
        }
    }
    fn new() -> Self{
        Self(1.0)
    }

    fn configGUI(&self, send: ParamSender) -> gtk::Box{
        let gain_db_box = gtk::Box::new(Orientation::Horizontal, 10);

        add_spin(&gain_db_box, &tr("Gain (db): "), -40.0, 40.0, 0.5, lin_to_db(self.0).into(), "gain_db", send);

        gain_db_box
    }

    fn set_param(&mut self, p: String, v: f32) {
        if p == "gain_db" { self.0 = db_to_lin(v); }
    }

    fn extract_config_sav(&self) -> EffectConfig {
        EffectConfig {
            kind: Self::kind().into(),
            enabled: true,
            params: vec![("gain_db".into(), lin_to_db(self.0))],
        }
    }

    fn kind() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("Gain")))
    }

    fn name() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("Gain")))
    }

    fn description() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("Adjusts the audio volume.")))
    }

    fn category() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("Dynamics")))
    }
}

// ───────────────────────────── Limiter ─────────────────────────────

pub struct LimiterFx {
    limit: f32,
    attack_ms: f32,
    release: f32,
    asc: bool,
    asc_level: f32,
    normalize: bool,

    delay: VecDeque<f32>,
    minima: VecDeque<(u64, f32)>,
    window: VecDeque<f32>,
    sum: f64,
    index: u64,
    env: f32,
    average: f32,

    //Für config
    release_ms: f32,
}

impl LimiterFx {
    pub fn create() -> Self {
        let mut fx = Self {
            limit: 1.0,
            attack_ms: 1.0,
            release: time_coeff(50.0, SAMPLE_RATE),
            asc: true,
            asc_level: 0.5,
            normalize: true,
            delay: VecDeque::new(),
            minima: VecDeque::new(),
            window: VecDeque::new(),
            sum: 0.0,
            index: 0,
            env: 1.0,
            average: 1.0,
            release_ms: 50.0,
        };
        fx.reset();
        fx
    }

    fn reset(&mut self) {
        let n = (self.attack_ms * SAMPLE_RATE as f32 / 1000.0).max(1.0) as usize;
        self.delay = std::iter::repeat(0.0).take(n - 1).collect();
        self.window = std::iter::repeat(1.0).take(n).collect();
        self.minima.clear();
        self.sum = n as f64;
        self.env = 1.0;
        self.average = 1.0;
    }
}

impl Effect for LimiterFx {
    fn process(&mut self, samples: &mut [f32]) {
        let n = self.window.len() as u64;
        let slow = time_coeff(1000.0, SAMPLE_RATE);
        let makeup = if self.normalize { 1.0 / self.limit } else { 1.0 };

        for s in samples.iter_mut() {
            let gain = (self.limit / s.abs().max(1e-10)).min(1.0);

            while self.minima.back().is_some_and(|&(_, g)| g >= gain) {
                self.minima.pop_back();
            }
            self.minima.push_back((self.index, gain));
            while self.minima.front().is_some_and(|&(i, _)| i + n <= self.index) {
                self.minima.pop_front();
            }
            self.index += 1;
            let min = self.minima.front().map_or(1.0, |&(_, g)| g);

            self.average = slow * self.average + (1.0 - slow) * min;
            let target = if self.asc {
                min.min(1.0 - self.asc_level * (1.0 - self.average))
            } else {
                min
            };

            self.env = if target < self.env {
                target
            } else {
                self.release * self.env + (1.0 - self.release) * target
            };

            self.sum += self.env as f64 - self.window.pop_front().unwrap_or(1.0) as f64;
            self.window.push_back(self.env);
            let smooth = (self.sum / n as f64) as f32;

            self.delay.push_back(*s);
            let delayed = self.delay.pop_front().unwrap_or(0.0);
            *s = (delayed * smooth).clamp(-self.limit, self.limit) * makeup;
        }
    }

    fn set_param(&mut self, p: String, v: f32) {
        match p.as_str() {
            "limit" => self.limit = db_to_lin(v.clamp(-40.0, 0.0)),
            "attack" => {
                self.attack_ms = v.clamp(0.1, 80.0);
                self.reset();
            }
            "release" => {
                self.release_ms = v.clamp(5.0, 1000.0);
                self.release = time_coeff(self.release_ms, SAMPLE_RATE);
            }
            "asc_enable" => self.asc = v > 0.5,
            "asc_level" => self.asc_level = v.clamp(0.0, 1.0),
            "normalize" => self.normalize = v > 0.5,
            _ => {}
        }
    }

    fn configGUI(&self, send: ParamSender) -> gtk::Box {
        let limiter_fx = gtk::Box::new(Orientation::Vertical, 10);

        add_spin(&limiter_fx, &tr("Limit (db): "), -40.0, 0.0, 0.5, lin_to_db(self.limit).into(), "limit", send.clone());
        add_spin(&limiter_fx, &tr("Attack (ms)"), 0.1, 80.0, 0.5, self.attack_ms.into(), "attack", send.clone());
        add_spin(&limiter_fx, &tr("Release (ms)"), 5.0, 1000.0, 1.0, self.release_ms.into(), "release", send.clone());

        let asc_enable = gtk::CheckButton::with_label(&tr("Enable ASC"));
        asc_enable.set_active(self.asc);
        limiter_fx.append(&asc_enable);
        asc_enable.connect_toggled({
            let send = send.clone();
            move |c| send("asc_enable", if c.is_active() { 1.0 } else { 0.0 })
        });

        add_spin(&limiter_fx, &tr("ASC level"), 0.0, 1.0, 0.05, self.asc_level.into(), "asc_level", send.clone());

        let normalize = gtk::CheckButton::with_label(&tr("Normalize to 0dB"));
        normalize.set_active(self.normalize);
        limiter_fx.append(&normalize);
        normalize.connect_toggled(move |c| {
            send("normalize", if c.is_active() { 1.0 } else { 0.0 })
        });

        limiter_fx
    }

    fn extract_config_sav(&self) -> EffectConfig {
        EffectConfig {
            kind: Self::kind().into(),
            enabled: true,
            params: vec![
                ("limit".into(), lin_to_db(self.limit)),
                ("attack".into(), self.attack_ms),
                ("release".into(), self.release_ms),
                ("asc_enable".into(), if self.asc { 1.0 } else { 0.0 }),
                ("asc_level".into(), self.asc_level),
                ("normalize".into(), if self.normalize { 1.0 } else { 0.0 }),
            ],
        }
    }

    fn kind() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("LimiterFx")))
    }

    fn new() -> Self {
        Self::create()
    }

    fn name() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("Limiter")))
    }

    fn description() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("")))
    }

    fn category() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("")))
    }
}

// ───────────────────────────── RRNois (nnnoiseless) ─────────────────────────────

const FRAME: usize = DenoiseState::FRAME_SIZE; // 480 Samples

pub struct DenoiseFx {
    state: HeapBox<DenoiseState<'static>>,
    input: [f32; FRAME],
    output: [f32; FRAME],
    pos: usize,
}

impl Effect for DenoiseFx {
    fn new() -> Self {
        Self {
            state: DenoiseState::new(),
            input: [0.0; FRAME],
            output: [0.0; FRAME],
            pos: 0,
        }
    }

    fn process(&mut self, samples: &mut [f32]) {
        for s in samples.iter_mut() {
            // RNNoise i16-Wertebereich
            self.input[self.pos] = *s * 32768.0;
            *s = self.output[self.pos] / 32768.0;
            self.pos += 1;

            if self.pos == FRAME {
                self.state.process_frame(&mut self.output, &self.input);
                self.pos = 0;
            }
        }
    }

    fn configGUI(&self, _send: ParamSender) -> gtk::Box {
        let denoise_fx = gtk::Box::new(Orientation::Vertical, 10);
        denoise_fx.append(&gtk::Label::new(Some(&tr("Keine Einstellungen"))));
         
        denoise_fx
    }

    fn extract_config_sav(&self) -> EffectConfig {
        EffectConfig {
            kind: Self::kind().into(),
            enabled: true,
            params: vec![],
        }
    }

    fn kind() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("DenoiseFx")))
    }

    fn name() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("Noise Suppression")))
    }

    fn description() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("")))
    }

    fn category() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("")))
    }
}

// ───────────────────────────── Bad Mic ─────────────────────────────

pub struct BadMicFx {
    badnis: u32, // 0 = Aussetzer, 1 = Überkomprimierung, 2 = Blechern
    strength: f32,

    muted: bool,
    remaining: usize,
    fade: f32,

    comp: CompressorFx,

    tone: Filter,
    comb: VecDeque<f32>,
}

impl BadMicFx {
    fn dropout(&mut self, x: f32) -> f32 {
        if self.remaining == 0 {
            self.muted = !self.muted;
            let r = rand::random::<f32>();
            let ms = if self.muted {
                30.0 + r * 250.0 * self.strength
            } else {
                100.0 + r * 1500.0 * (1.1 - self.strength)
            };
            self.remaining = (ms * SAMPLE_RATE as f32 / 1000.0) as usize;
        }
        self.remaining -= 1;

        let target = if self.muted { 0.0 } else { 1.0 };
        self.fade += (target - self.fade) * 0.01;
        x * self.fade
    }

    fn crush(&mut self, x: f32) -> f32 {
        let drive = 1.0 + 7.0 * self.strength;
        (self.comp.tick(x) * drive).clamp(-0.6, 0.6)
    }

    fn tinny(&mut self, x: f32) -> f32 {
        let filtered = self.tone.sections.iter_mut().fold(x, |v, s| s.tick(v));

        let echo = self.comb.pop_front().unwrap_or(0.0);
        let y = filtered + echo * 0.7;
        self.comb.push_back(y);

        (x + (y * 0.6 - x) * self.strength).clamp(-1.0, 1.0)
    }
}

impl Effect for BadMicFx {
    fn new() -> Self {
        let mut tone = Filter::highpass(4, 700.0, SAMPLE_RATE);
        tone.sections.extend(Filter::lowpass(4, 3500.0, SAMPLE_RATE).sections);
        tone.sections.extend(Filter::peaking(1800.0, 3.0, 10.0, SAMPLE_RATE).sections);

        let comp = Compressor::new(-45.0, 20.0, 0.5, 30.0).with_makeup(24.0);

        Self {
            badnis: 0,
            strength: 0.7,
            muted: true,
            remaining: 0,
            fade: 1.0,
            comp: CompressorFx::create(comp, SAMPLE_RATE),
            tone,
            comb: std::iter::repeat(0.0).take(72).collect(),
        }
    }

    fn process(&mut self, samples: &mut [f32]) {
        for s in samples.iter_mut() {
            *s = match self.badnis {
                0 => self.dropout(*s),
                1 => self.crush(*s),
                _ => self.tinny(*s),
            };
        }
    }

    fn set_param(&mut self, p: String, v: f32) {
        match p.as_str() {
            "badnis" => self.badnis = v as u32,
            "strength" => self.strength = v.clamp(0.0, 1.0),
            _ => {}
        }
    }

    fn configGUI(&self, send: ParamSender) -> gtk::Box {
        let bad_mic_fx = gtk::Box::new(Orientation::Vertical, 10);

        let names = [tr("Aussetzer"), tr("Überkomprimierung"), tr("Blechern")];
        let refs: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
        let selector = gtk::DropDown::from_strings(&refs);
        selector.set_selected(self.badnis.into());
        bad_mic_fx.append(&selector);

        add_spin(&bad_mic_fx, &tr("Stärke"), 0.0, 1.0, 0.05, self.strength.into(), "strength", send.clone());

        selector.connect_selected_notify(move |d| send("badnis", d.selected() as f32));

        bad_mic_fx
    }

    fn extract_config_sav(&self) -> EffectConfig {
        EffectConfig {
            kind: Self::kind().into(),
            enabled: true,
            params: vec![
                ("badnis".into(), self.badnis as f32),
                ("strength".into(), self.strength),
            ],
        }
    }

    fn kind() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("BadMicFx")))
    }

    fn name() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("Bad Mic")))
    }

    fn description() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("")))
    }

    fn category() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("")))
    }
}
