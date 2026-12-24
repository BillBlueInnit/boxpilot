//! Windows material underlays. Acrylic uses DWM blur with one plain
//! colour brush for light-mode contrast. Only Frosted builds a blur effect.
//!
//! GPUI attaches its premultiplied-alpha DXGI swapchain to the window's
//! `topmost = true` DirectComposition slot. This module attaches a pure
//! `Windows.UI.Composition` visual tree to the free `topmost = false` slot
//! directly underneath GPUI. Frosted uses two visuals:
//!
//! 1. `blur_visual`: live `HostBackdropBrush` → Direct2D `Saturation` → Direct2D
//!    `GaussianBlur` (30 px, `Hard` border mode) — zero Windows Acrylic grain noise,
//!    smooth wide-radius macOS blur, subtle vibrancy color boost.
//! 2. `tint_visual`: a spatially varying light or dark
//!    luminosity veil composited on the GPU *under* GPUI's swapchain so GPUI never
//!    stacks two translucent light fills (preventing grey card compositing).

use crate::preferences::Backdrop;
use std::cell::RefCell;
use std::sync::Mutex;

use windows::Foundation::Numerics::Vector2;
use windows::Foundation::{IPropertyValue, PropertyValue};
use windows::Graphics::Effects::{
    IGraphicsEffect, IGraphicsEffect_Impl, IGraphicsEffectSource, IGraphicsEffectSource_Impl,
};
use windows::System::DispatcherQueueController;
use windows::UI::Color;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{
    CompositionBrush, CompositionColorBrush, CompositionColorGradientStop,
    CompositionEffectSourceParameter, Compositor, ContainerVisual, SpriteVisual,
};
use windows::Win32::Foundation::{E_INVALIDARG, E_NOTIMPL, HWND};
use windows::Win32::Graphics::Direct2D::{
    CLSID_D2D1GaussianBlur, CLSID_D2D1Saturation, D2D1_GAUSSIANBLUR_OPTIMIZATION_BALANCED,
};
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::Graphics::Direct2D::{
    GRAPHICS_EFFECT_PROPERTY_MAPPING, IGraphicsEffectD2D1Interop, IGraphicsEffectD2D1Interop_Impl,
};
use windows::Win32::System::WinRT::{
    CreateDispatcherQueueController, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT, DispatcherQueueOptions,
};
use windows_core::{GUID, HSTRING, Interface, PCWSTR, Result, implement};

/// A single grain-free blur per window. Changing opacity never changes its radius.
const BLUR_STD_DEV: f32 = 30.0;
const LIGHT_SATURATION: f32 = 1.26;
const DARK_SATURATION: f32 = 1.27;

// The navigation side admits more colour than the reading surface. These are
// opacities, not the percentages stored in desktop.json. One linear brush
// interpolates them for the entire window, including during live resize.
const LIGHT_TINT: [[u8; 3]; 5] = [
    [255, 255, 255],
    [243, 249, 250],
    [225, 240, 244],
    [196, 222, 230],
    [146, 180, 193],
];
const DARK_TINT: [[u8; 3]; 5] = [
    [255, 255, 255],
    [230, 239, 245],
    [184, 212, 221],
    [149, 176, 191],
    [98, 124, 141],
];
const STOPS: [f32; 3] = [0.0, 0.35, 1.0];

#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct SaturationEffect {
    name: Mutex<HSTRING>,
    saturation: f32,
    source: IGraphicsEffectSource,
}

impl IGraphicsEffectSource_Impl for SaturationEffect_Impl {}

impl IGraphicsEffect_Impl for SaturationEffect_Impl {
    fn Name(&self) -> Result<HSTRING> {
        Ok(self.name.lock().unwrap().clone())
    }

    fn SetName(&self, name: &HSTRING) -> Result<()> {
        *self.name.lock().unwrap() = name.clone();
        Ok(())
    }
}

impl IGraphicsEffectD2D1Interop_Impl for SaturationEffect_Impl {
    fn GetEffectId(&self) -> Result<GUID> {
        Ok(CLSID_D2D1Saturation)
    }

    fn GetNamedPropertyMapping(
        &self,
        _name: &PCWSTR,
        _index: *mut u32,
        _mapping: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING,
    ) -> Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn GetPropertyCount(&self) -> Result<u32> {
        Ok(1)
    }

    fn GetProperty(&self, index: u32) -> Result<IPropertyValue> {
        match index {
            0 => PropertyValue::CreateSingle(self.saturation)?.cast(),
            _ => Err(E_INVALIDARG.into()),
        }
    }

    fn GetSource(&self, index: u32) -> Result<IGraphicsEffectSource> {
        match index {
            0 => Ok(self.source.clone()),
            _ => Err(E_INVALIDARG.into()),
        }
    }

    fn GetSourceCount(&self) -> Result<u32> {
        Ok(1)
    }
}

#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct GaussianBlurEffect {
    name: Mutex<HSTRING>,
    std_dev: f32,
    source: IGraphicsEffectSource,
}

impl IGraphicsEffectSource_Impl for GaussianBlurEffect_Impl {}

impl IGraphicsEffect_Impl for GaussianBlurEffect_Impl {
    fn Name(&self) -> Result<HSTRING> {
        Ok(self.name.lock().unwrap().clone())
    }

    fn SetName(&self, name: &HSTRING) -> Result<()> {
        *self.name.lock().unwrap() = name.clone();
        Ok(())
    }
}

impl IGraphicsEffectD2D1Interop_Impl for GaussianBlurEffect_Impl {
    fn GetEffectId(&self) -> Result<GUID> {
        Ok(CLSID_D2D1GaussianBlur)
    }

    fn GetNamedPropertyMapping(
        &self,
        _name: &PCWSTR,
        _index: *mut u32,
        _mapping: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING,
    ) -> Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn GetPropertyCount(&self) -> Result<u32> {
        Ok(3)
    }

    fn GetProperty(&self, index: u32) -> Result<IPropertyValue> {
        match index {
            0 => PropertyValue::CreateSingle(self.std_dev)?.cast(),
            1 => PropertyValue::CreateUInt32(D2D1_GAUSSIANBLUR_OPTIMIZATION_BALANCED.0 as u32)?
                .cast(),
            // D2D1_BORDER_MODE_HARD = 1: clamp edges so blur never vignettes at the window borders.
            2 => PropertyValue::CreateUInt32(1)?.cast(),
            _ => Err(E_INVALIDARG.into()),
        }
    }

    fn GetSource(&self, index: u32) -> Result<IGraphicsEffectSource> {
        match index {
            0 => Ok(self.source.clone()),
            _ => Err(E_INVALIDARG.into()),
        }
    }

    fn GetSourceCount(&self) -> Result<u32> {
        Ok(1)
    }
}

// DWM already samples, blurs and textures the desktop. Bring up the light
// background rather than masking it with nearly opaque white cards.
pub(crate) fn acrylic_tint(tier: usize) -> Color {
    Color {
        A: [255, 213, 166, 112, 68][tier.min(4)],
        R: 248,
        G: 249,
        B: 252,
    }
}

/// Limit wallpaper colour without stacking a second blur or GPUI alpha fills.
fn mica_tint(dark: bool, tier: usize, alt: bool) -> Color {
    let [r, g, b] = if dark { [39, 40, 45] } else { [247, 248, 251] };
    let levels = match (dark, alt) {
        (true, true) => [255, 224, 178, 120, 62],
        (true, false) => [255, 208, 154, 96, 44],
        (false, true) => [255, 203, 144, 84, 35],
        (false, false) => [255, 185, 118, 66, 25],
    };
    Color {
        A: levels[tier.min(4)],
        R: r,
        G: g,
        B: b,
    }
}

enum Underlay {
    Flat(Backdrop, CompositionColorBrush),
    Frosted {
        blur: SpriteVisual,
        stops: [CompositionColorGradientStop; 3],
    },
}

struct MaterialState {
    _queue: Option<DispatcherQueueController>,
    compositor: Compositor,
    target_hwnd: isize,
    target: Option<DesktopWindowTarget>,
    _root: Option<ContainerVisual>,
    layer: Option<Underlay>,
    applied: Option<(bool, usize)>,
    #[cfg(test)]
    builds: usize,
}

thread_local! {
    static STATE: RefCell<Option<MaterialState>> = const { RefCell::new(None) };
}

fn ensure_state(slot: &mut Option<MaterialState>) -> Result<&mut MaterialState> {
    if slot.is_none() {
        let options = DispatcherQueueOptions {
            dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_NONE,
        };
        let queue = unsafe { CreateDispatcherQueueController(options) }.ok();
        let compositor = Compositor::new()?;
        *slot = Some(MaterialState {
            _queue: queue,
            compositor,
            target_hwnd: 0,
            target: None,
            _root: None,
            layer: None,
            applied: None,
            #[cfg(test)]
            builds: 0,
        });
    }
    Ok(slot.as_mut().unwrap())
}

fn build_vibrancy_brush(
    compositor: &Compositor,
    dark: bool,
    blur_std_dev: f32,
) -> Result<CompositionBrush> {
    let source_name = HSTRING::from("backdrop");
    let source_param: IGraphicsEffectSource =
        CompositionEffectSourceParameter::Create(&source_name)?.cast()?;

    let saturation: IGraphicsEffectSource = SaturationEffect {
        name: Mutex::new(HSTRING::from("Saturation")),
        saturation: if dark {
            DARK_SATURATION
        } else {
            LIGHT_SATURATION
        },
        source: source_param,
    }
    .into();

    let blur: IGraphicsEffect = GaussianBlurEffect {
        name: Mutex::new(HSTRING::from("Blur")),
        std_dev: blur_std_dev,
        source: saturation,
    }
    .into();

    let factory = compositor.CreateEffectFactory(&blur)?;
    let effect_brush = factory.CreateBrush()?;
    let host_backdrop = compositor.CreateHostBackdropBrush()?;
    effect_brush.SetSourceParameter(&source_name, &host_backdrop)?;
    effect_brush.cast()
}

fn tint_color(dark: bool, tier: usize, stop: usize) -> Color {
    let (opacity, rgb) = if dark {
        (DARK_TINT, [[30, 35, 46], [29, 31, 38], [32, 32, 36]])
    } else {
        (
            LIGHT_TINT,
            [[233, 243, 255], [246, 247, 252], [249, 248, 251]],
        )
    };
    let [r, g, b] = rgb[stop];
    Color {
        A: opacity[tier.min(4)][stop],
        R: r,
        G: g,
        B: b,
    }
}

fn ensure_target(
    st: &mut MaterialState,
    raw_hwnd: *mut std::ffi::c_void,
    material: Backdrop,
) -> Result<()> {
    let hwnd_key = raw_hwnd as isize;
    if st.target_hwnd == hwnd_key
        && st.target.is_some()
        && st.layer.as_ref().is_some_and(|l| match l {
            Underlay::Flat(m, _) => *m == material,
            Underlay::Frosted { .. } => material == Backdrop::Frosted,
        })
    {
        return Ok(());
    }
    st.detach();
    let interop: ICompositorDesktopInterop = st.compositor.cast()?;
    // The GPUI swapchain occupies the topmost slot of this same HWND.
    let target = unsafe { interop.CreateDesktopWindowTarget(HWND(raw_hwnd), false) }?;
    let root = st.compositor.CreateContainerVisual()?;
    let full = Vector2 { X: 1.0, Y: 1.0 };
    root.SetRelativeSizeAdjustment(full)?;
    let children = root.Children()?;
    let tint_visual = st.compositor.CreateSpriteVisual()?;
    tint_visual.SetRelativeSizeAdjustment(full)?;
    let layer = if material != Backdrop::Frosted {
        let brush = st.compositor.CreateColorBrush()?;
        tint_visual.SetBrush(&brush)?;
        Underlay::Flat(material, brush)
    } else {
        let blur = st.compositor.CreateSpriteVisual()?;
        blur.SetRelativeSizeAdjustment(full)?;
        children.InsertAtTop(&blur)?;
        let gradient = st.compositor.CreateLinearGradientBrush()?;
        gradient.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        gradient.SetEndPoint(Vector2 { X: 1.0, Y: 0.08 })?;
        let collection = gradient.ColorStops()?;
        let make_stop = |offset| -> Result<CompositionColorGradientStop> {
            let stop = st
                .compositor
                .CreateColorGradientStopWithOffsetAndColor(offset, Color::default())?;
            collection.Append(&stop)?;
            Ok(stop)
        };
        let [a, b, c] = STOPS;
        let tint = [make_stop(a)?, make_stop(b)?, make_stop(c)?];
        tint_visual.SetBrush(&gradient)?;

        Underlay::Frosted { blur, stops: tint }
    };
    children.InsertAtTop(&tint_visual)?;
    target.SetRoot(&root)?;
    st.target_hwnd = hwnd_key;
    st.target = Some(target);
    st._root = Some(root);
    st.layer = Some(layer);
    Ok(())
}

impl MaterialState {
    fn set_appearance(&mut self, dark: bool, tier: usize) -> Result<()> {
        let tier = tier.min(4);
        if self.applied == Some((dark, tier)) {
            return Ok(());
        }
        match self
            .layer
            .as_ref()
            .ok_or_else(|| windows_core::Error::from(E_INVALIDARG))?
        {
            Underlay::Flat(material @ (Backdrop::Mica | Backdrop::MicaAlt), brush) => {
                brush.SetColor(mica_tint(dark, tier, *material == Backdrop::MicaAlt))?;
            }
            Underlay::Flat(_, brush) => {
                if dark {
                    return Err(E_INVALIDARG.into());
                }
                brush.SetColor(acrylic_tint(tier))?;
            }
            Underlay::Frosted { blur, stops } => {
                if self.applied.is_none_or(|(previous, _)| previous != dark) {
                    let brush = build_vibrancy_brush(&self.compositor, dark, BLUR_STD_DEV)?;
                    blur.SetBrush(&brush)?;
                    #[cfg(test)]
                    {
                        self.builds += 1;
                    }
                }
                for (i, stop) in stops.iter().enumerate() {
                    stop.SetColor(tint_color(dark, tier, i))?;
                }
            }
        }
        self.applied = Some((dark, tier));
        Ok(())
    }

    fn detach(&mut self) {
        if let Some(target) = self.target.take() {
            let _ = target.SetRoot(None);
        }
        self._root = None;
        self.layer = None;
        self.applied = None;
        self.target_hwnd = 0;
    }
}

/// Change transparency in place without replacing the target or any effects.
pub fn retint(dark: bool, tier: usize) -> bool {
    STATE.with(|cell| {
        let mut slot = cell.borrow_mut();
        let Some(st) = slot.as_mut() else {
            return false;
        };
        st.applied.is_some_and(|(theme, _)| theme == dark) && st.set_appearance(dark, tier).is_ok()
    })
}

/// Activates or updates the GPU compositor vibrancy layer underneath `hwnd`.
/// Returns `true` if the compositor layer is active, `false` on unsupported setups.
pub fn apply(raw_hwnd: *mut std::ffi::c_void, dark: bool, tier: usize) -> bool {
    install(raw_hwnd, dark, tier, Backdrop::Frosted)
}

pub fn apply_acrylic(raw_hwnd: *mut std::ffi::c_void, tier: usize) -> bool {
    install(raw_hwnd, false, tier, Backdrop::Acrylic)
}

pub fn apply_mica(raw_hwnd: *mut std::ffi::c_void, dark: bool, tier: usize, alt: bool) -> bool {
    install(
        raw_hwnd,
        dark,
        tier,
        if alt {
            Backdrop::MicaAlt
        } else {
            Backdrop::Mica
        },
    )
}

fn install(raw_hwnd: *mut std::ffi::c_void, dark: bool, tier: usize, material: Backdrop) -> bool {
    STATE.with(|cell| {
        let mut slot = cell.borrow_mut();
        let res: Result<()> = (|| {
            let st = ensure_state(&mut slot)?;
            ensure_target(st, raw_hwnd, material)?;
            st.set_appearance(dark, tier)
        })();
        match res {
            Ok(()) => true,
            Err(e) => {
                if let Some(st) = slot.as_mut() {
                    st.detach();
                }
                log::warn!("window material underlay unavailable: {e}");
                false
            }
        }
    })
}

/// Release the current window underlay when changing materials or closing.
pub fn clear() {
    STATE.with(|cell| {
        if let Some(st) = cell.borrow_mut().as_mut() {
            st.detach();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn balanced_is_the_default_and_ultra_exposes_more_backdrop() {
        let settings = crate::preferences::DesktopSettings::default();
        assert_eq!(
            crate::ui::layout::transparency_tier_for(settings.transparency),
            2
        );
        for dark in [false, true] {
            for alt in [true, false] {
                let levels = [0, 1, 2, 3, 4].map(|tier| mica_tint(dark, tier, alt).A);
                assert_eq!(levels[0], 255);
                assert!(levels.windows(2).all(|p| p[0] > p[1]));
            }
            for i in 0..STOPS.len() {
                let tint = [0, 1, 2, 3, 4].map(|tier| tint_color(dark, tier, i).A);
                assert_eq!(tint[0], 255);
                assert!(tint.windows(2).all(|pair| pair[0] > pair[1]));
                assert!(tint[2] - tint[4] >= 48);
            }
            for tier in 1..=4 {
                assert!(tint_color(dark, tier, 0).A < tint_color(dark, tier, 2).A);
            }
        }
    }

    #[test]
    #[ignore = "requires a Windows composition session"]
    fn retint_keeps_the_same_effect() {
        use std::ptr::null_mut;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, WS_OVERLAPPEDWINDOW,
        };
        let class: Vec<u16> = "STATIC".encode_utf16().chain(Some(0)).collect();
        // SAFETY: a private hidden system-class window, created and released on this thread.
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class.as_ptr(),
                class.as_ptr(),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                1024,
                720,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
            )
        };
        assert!(!hwnd.is_null());
        let test = (|| -> Result<()> {
            use windows_sys::Win32::Graphics::Dwm::{
                DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmGetWindowAttribute,
            };
            crate::platform::apply_native_frame(hwnd);
            let mut corner = 0i32;
            // SAFETY: this test owns the HWND and the output holds one DWM enum.
            let hr = unsafe {
                DwmGetWindowAttribute(
                    hwnd,
                    DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                    (&mut corner as *mut i32).cast(),
                    4,
                )
            };
            if hr == 0 {
                assert_eq!(corner, DWMWCP_ROUND);
            }
            STATE.with(|cell| {
                let mut slot = cell.borrow_mut();
                let st = ensure_state(&mut slot)?;
                ensure_target(st, hwnd, Backdrop::Frosted)?;
                st.set_appearance(false, 2)
            })?;
            let builds = || STATE.with(|c| c.borrow().as_ref().unwrap().builds);
            let start = std::time::Instant::now();
            for i in 0..1000 {
                assert!(retint(false, 1 + i % 4));
            }
            eprintln!(
                "1000 tint submissions: {:?}, effect builds: {}",
                start.elapsed(),
                builds()
            );
            assert_eq!(builds(), 1);
            assert!(apply(hwnd, true, 2));
            assert!(apply(hwnd, true, 2));
            assert_eq!(builds(), 2);
            clear();
            assert!(apply_acrylic(hwnd, 2));
            for i in 0..1000 {
                let tier = 1 + i % 4;
                assert!(retint(false, tier));
                STATE.with(|cell| {
                    let st = cell.borrow();
                    let Some(Underlay::Flat(Backdrop::Acrylic, brush)) =
                        &st.as_ref().unwrap().layer
                    else {
                        panic!("unexpected effect")
                    };
                    assert_eq!(brush.Color().unwrap().A, acrylic_tint(tier).A);
                });
            }
            assert_eq!(builds(), 2);
            assert!(!retint(true, 2));
            for alt in [false, true] {
                for dark in [true, false] {
                    assert!(apply_mica(hwnd, dark, 2, alt));
                    for i in 0..1000 {
                        assert!(retint(dark, 1 + i % 4));
                    }
                    assert!(!retint(!dark, 2));
                    STATE.with(|cell| {
                        let st = cell.borrow();
                        let Some(Underlay::Flat(kind, brush)) = &st.as_ref().unwrap().layer else {
                            panic!("expected flat tint")
                        };
                        assert_eq!(
                            *kind,
                            if alt {
                                Backdrop::MicaAlt
                            } else {
                                Backdrop::Mica
                            }
                        );
                        assert_eq!(brush.Color().unwrap().A, mica_tint(dark, 4, alt).A);
                    });
                }
                assert_eq!(builds(), 2);
            }
            assert!(apply(hwnd, false, 2));
            assert_eq!(builds(), 3);
            clear();
            assert!(!retint(true, 3));
            Ok(())
        })();
        clear();
        // SAFETY: still on the creating thread, with the target detached.
        unsafe {
            DestroyWindow(hwnd);
        }
        test.unwrap();
    }
}
