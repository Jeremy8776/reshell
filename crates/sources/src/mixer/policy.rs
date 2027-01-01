//! Which output or microphone is in use. Windows has no official way to change that for all programs. This is the one that its own
//! settings use and every program of this kind, and it has been the same since Windows 7. Its description is the one of Mixer by
//! Matisse Duffield, under the MIT licence: https://github.com/matisseduffield/mixer
//!
//! When Windows drops it some day, asking for it fails and nothing else happens.
use windows::Win32::Media::Audio::ERole;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::core::{GUID, HRESULT, HSTRING, IUnknown, IUnknown_Vtbl, PCWSTR, Result, interface};

// The first ten are not used and only keep their places.
#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    fn a(&self) -> HRESULT;
    fn b(&self) -> HRESULT;
    fn c(&self) -> HRESULT;
    fn d(&self) -> HRESULT;
    fn e(&self) -> HRESULT;
    fn f(&self) -> HRESULT;
    fn g(&self) -> HRESULT;
    fn h(&self) -> HRESULT;
    fn i(&self) -> HRESULT;
    fn j(&self) -> HRESULT;
    fn set_default_endpoint(&self, id: PCWSTR, role: ERole) -> HRESULT;
}

const POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

/// Use this device for each of these purposes.
pub fn choose(id: &str, roles: &[ERole]) -> Result<()> {
    unsafe {
        let policy: IPolicyConfig = CoCreateInstance(&POLICY_CONFIG, None, CLSCTX_ALL)?;
        let id = HSTRING::from(id);
        roles.iter().try_for_each(|r| policy.set_default_endpoint(PCWSTR(id.as_ptr()), *r).ok())
    }
}
