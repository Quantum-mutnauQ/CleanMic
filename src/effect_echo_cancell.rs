use crate::i18n::tr;
use crate::effects::{Effect, ParamSender};
use crate::config::EffectConfig;
use aec3::nodes::audio::AudioFormat;
use aec3::pipelines::linear::{self, LinearPipeline};
use gtk::prelude::*;
use gtk::*;
use std::{cell::{Cell, RefCell}, collections::VecDeque, mem::ManuallyDrop, rc::Rc, sync::Mutex};

pub static SINKS: Mutex<Vec<(u32, String, String)>> = Mutex::new(Vec::new());
pub static ECHO_REF: Mutex<VecDeque<f32>> = Mutex::new(VecDeque::new());

const FRAME: usize = 480; // 10 ms bei 48 kHz


thread_local! {
    static AEC: RefCell<Option<Option<ManuallyDrop<LinearPipeline>>>> = const { RefCell::new(None) };
}

fn create_aec() -> Option<LinearPipeline> {
    let format = AudioFormat::ten_ms(48_000, 1);
    linear::builder(format, format)
        .enable_noise_suppression(false) // ne, da schon nois supression effeckt
        .enable_gain_controller2(false)
        .enable_post_filter(false)
        .build().map_err(|e| eprintln!("{}{}", tr("AEC3 konnte nicht gestartet werden: "), e)).ok()
}

pub struct EchoCanncellFx {
    input: [f32; FRAME],
    outut: [f32; FRAME],
    render: [f32; FRAME],
    pos: usize,
}

impl EchoCanncellFx {
    fn process_frame(&mut self) {
        AEC.with_borrow_mut(|slot| {
            match slot.get_or_insert_with(|| create_aec().map(ManuallyDrop::new)) {
                Some(aec) => self.cancel(aec),
                None => self.outut = self.input,
            }
        });
    }

    fn cancel(&mut self, aec: &mut LinearPipeline) {
        // zu großen Rückstau verwerfen
        {
            let mut q = ECHO_REF.lock().unwrap();
            if q.len() > 10 * FRAME {
                let old = q.len() - 2 * FRAME;
                q.drain(..old);
            }
        }
        // zuerst die Referenz einspeisen
        loop {
            {
                let mut q = ECHO_REF.lock().unwrap();
                if q.len() < FRAME {
                    break;
                }
                for (d, s) in self.render.iter_mut().zip(q.drain(..FRAME)) {
                    *d = s;
                }
            }

            if let Err(e) = aec.handle_render_frame(&self.render) {
                eprintln!("AEC3 Referenz: {e}");
            }
        }
        // dann das Mikrofon bereinigen
        match aec.process_capture_frame(&self.input, &mut self.outut) {
            Ok(true) => {}
            Ok(false) => self.outut = self.input,
            Err(e) => {
                eprintln!("AEC3: {e}");
                self.outut = self.input;
            }
        }
    }
}

impl Effect for EchoCanncellFx {
    fn new() -> Self {
        Self { input: [0.0; FRAME], outut: [0.0; FRAME], render: [0.0; FRAME], pos: 0 }
    }

    fn process(&mut self, samples: &mut [f32]) {
        for s in samples.iter_mut() {
            self.input[self.pos] = *s;
            *s = self.outut[self.pos];
            self.pos += 1;

            if self.pos == FRAME {
                self.process_frame();
                self.pos = 0;
            }
        }
    }


    fn configGUI(&self, send: ParamSender) -> gtk::Box {
        let echo_canncell_fx = gtk::Box::new(Orientation::Vertical, 10);

        let model = gtk::StringList::new(&[&tr("Standardausgabe")]);
        let selector = gtk::DropDown::new(Some(model.clone()), None::<gtk::Expression>);
        echo_canncell_fx.append(&selector);

        let ids = Rc::new(RefCell::new(vec![0u32]));
        let updatingthismadnis = Rc::new(Cell::new(false));

        selector.connect_selected_notify({
            let (ids, updating, send) = (ids.clone(), updatingthismadnis.clone(), send.clone());
            move |d| {
                if updating.get() {
                    return;
                }
                if let Some(&id) = ids.borrow().get(d.selected() as usize) {
                    send("echo_output", id as f32);
                }
            }
        });

        send("echo_output", 0.0);

        let weak = selector.downgrade();
        let refresh = move || {
            let Some(dropdown) = weak.upgrade() else { return glib::ControlFlow::Break };
            let sinks = SINKS.lock().unwrap().clone();
            let new_ids: Vec<u32> = std::iter::once(0).chain(sinks.iter().map(|s| s.0)).collect();
            if new_ids == *ids.borrow() {
                return glib::ControlFlow::Continue;
            }

            let selected = ids.borrow().get(dropdown.selected() as usize).copied().unwrap_or(0);
            let posssssss = new_ids.iter().position(|&id| id == selected);
            let names: Vec<&str> = sinks.iter().map(|s| s.2.as_str()).collect();

            updatingthismadnis.set(true);
            model.splice(1, model.n_items() - 1, &names);
            *ids.borrow_mut() = new_ids;
            selector.set_selected(posssssss.unwrap_or(0) as u32);
            updatingthismadnis.set(false);

            if posssssss.is_none() {
                send("echo_output", 0.0);
            }
            glib::ControlFlow::Continue
        };
        refresh();
        glib::timeout_add_seconds_local(3, refresh); // Alle 3 Secunden auffrischen

        echo_canncell_fx
    }

    fn extract_config_sav(&self) -> EffectConfig {
        EffectConfig {
            kind: Self::kind().into(),
            enabled: true,
            params: vec![],
        }
    }

    fn kind() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("EchoCanncellFx")))
    }

    fn name() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("Echo Cancelling")))
    }

    fn description() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("")))
    }

    fn category() -> &'static String {
        std::boxed::Box::leak(std::boxed::Box::new(tr("")))
    }
}
