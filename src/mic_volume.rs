use pipewire as pw;
use pw::{device::{Device, DeviceListener}, node::{Node, NodeListener}};
use pw::{properties::PropertiesBox, registry::{GlobalObject, RegistryRc}};
use pw::spa::{self, param::ParamType};
use spa::pod::{deserialize::PodDeserializer, serialize::PodSerializer, Object, Pod, Property, Value, ValueArray};
use spa::utils::SpaTypes;
use std::{cell::RefCell, collections::HashMap, rc::Rc};

pub type Globals<K> = Rc<RefCell<HashMap<K, GlobalObject<PropertiesBox>>>>;
type Callback = Rc<dyn Fn(f64)>;

#[derive(Default)]
struct State {
    hardware: bool,            // Mikrofon gehört zu einer Soundkarte
    route: Option<(i32, i32)>, // (Route-Index, Profil-Device)
    channels: usize,
}

pub struct MicControl {
    node: Rc<Node>,
    device: Rc<RefCell<Option<(Device, DeviceListener)>>>,
    state: Rc<RefCell<State>>,
    _listener: NodeListener,
}

fn object(pod: &Pod) -> Option<Object> {
    match PodDeserializer::deserialize_any_from(pod.as_bytes()).ok()?.1 {
        Value::Object(o) => Some(o),
        _ => None,
    }
}

fn get(o: &Object, key: u32) -> Option<&Value> {
    o.properties.iter().find(|p| p.key == key).map(|p| &p.value)
}

/// Meldet die Lautstärke in % (kubisch, wie in den Systemeinstellungen)
fn report(props: &Object, state: &RefCell<State>, on_change: &Callback) {
    if let Some(Value::ValueArray(ValueArray::Float(v))) = get(props, spa::sys::SPA_PROP_channelVolumes) {
        if v.is_empty() {
            return;
        }
        state.borrow_mut().channels = v.len();
        let max = v.iter().copied().fold(0.0f32, f32::max);
        on_change((max as f64).cbrt() * 100.0);
    }
}

impl MicControl {
    pub fn new(registry: &RegistryRc, name: &str, nodes: &Globals<String>, devices: &Globals<u32>, on_change: impl Fn(f64) + 'static) -> Option<Self> {
        let node: Rc<Node> = Rc::new(registry.bind(nodes.borrow().get(name)?).ok()?);
        let on_change: Callback = Rc::new(on_change);
        let state: Rc<RefCell<State>> = Default::default();
        let device: Rc<RefCell<Option<(Device, DeviceListener)>>> = Default::default();

        let listener = node
            .add_listener_local()
            .info({
                let (registry, devices, deice) = (registry.clone(), devices.clone(), device.clone());
                let (state, on_change) = (state.clone(), on_change.clone());
                move |info| {
                    if deice.borrow().is_some() {
                        return;
                    }
                    let Some(props) = info.props() else { return };
                    let id = props.get("device.id").and_then(|s| s.parse::<u32>().ok());
                    let profile = props.get("card.profile.device").and_then(|s| s.parse::<i32>().ok());
                    let (Some(id), Some(profile)) = (id, profile) else { return };
                    let devices = devices.borrow();
                    let Some(global) = devices.get(&id) else { return };
                    let Ok(dev) = registry.bind::<Device, _>(global) else { return };
                    state.borrow_mut().hardware = true;

                    let (state, on_change) = (state.clone(), on_change.clone());
                    let dev_listener = dev
                        .add_listener_local()
                        .param(move |_, id, _, _, pod| {
                            if id != ParamType::Route {
                                return;
                            }
                            let Some(route) = pod.and_then(object) else { return };
                            let Some(&Value::Int(d)) = get(&route, spa::sys::SPA_PARAM_ROUTE_device) else { return };
                            let Some(&Value::Int(index)) = get(&route, spa::sys::SPA_PARAM_ROUTE_index) else { return };
                            if d != profile {
                                return;
                            }
                            state.borrow_mut().route = Some((index, d));
                            if let Some(Value::Object(p)) = get(&route, spa::sys::SPA_PARAM_ROUTE_props) {
                                report(p, &state, &on_change);
                            }
                        })
                        .register();
                    dev.subscribe_params(&[ParamType::Route]);
                    *deice.borrow_mut() = Some((dev, dev_listener));
                }
            })
            .param({
                let (state, on_change) = (state.clone(), on_change.clone());
                move |_, id, _, _, pod| {
                    if let Some(props) = pod.and_then(object) {
                        report(&props, &state, &on_change);
                    }
                }
            })
            .register();
        node.subscribe_params(&[ParamType::Props]);

        Some(Self { node, device, state, _listener: listener })
    }

    pub fn set_volume(&self, percent: f64) {
        let (hardware, route, channels) = {
            let s = self.state.borrow();
            (s.hardware, s.route, s.channels)
        };
        if channels == 0 {
            return; // noch keine Werte vom Server
        }
        let linear = (percent.max(0.0) / 100.0).powi(3) as f32;
        let props = Value::Object(Object {
            type_: SpaTypes::ObjectParamProps.as_raw(),
            id: ParamType::Route.as_raw(),
            properties: vec![Property::new(
                spa::sys::SPA_PROP_channelVolumes,
                Value::ValueArray(ValueArray::Float(vec![linear; channels])),
            )],
        });

        if hardware {
            let (Some((index, profile)), Some((dev, _))) = (route, &*self.device.borrow()) else { return };
            let value = Value::Object(Object {
                type_: SpaTypes::ObjectParamRoute.as_raw(),
                id: ParamType::Route.as_raw(),
                properties: vec![
                    Property::new(spa::sys::SPA_PARAM_ROUTE_index, Value::Int(index)),
                    Property::new(spa::sys::SPA_PARAM_ROUTE_device, Value::Int(profile)),
                    Property::new(spa::sys::SPA_PARAM_ROUTE_props, props),
                    Property::new(spa::sys::SPA_PARAM_ROUTE_save, Value::Bool(true)),
                ],
            });
            send(&value, |pod| dev.set_param(ParamType::Route, 0, pod));
        } else {
            send(&props, |pod| self.node.set_param(ParamType::Props, 0, pod));
        }
    }
}

fn send(value: &Value, set: impl FnOnce(&Pod)) {
    let Ok((cursor, _)) = PodSerializer::serialize(std::io::Cursor::new(Vec::new()), value) else { return };
    if let Some(pod) = Pod::from_bytes(&cursor.into_inner()) {
        set(pod);
    }
}
