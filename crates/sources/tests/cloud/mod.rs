//! Files that are only online, made up for the tests. Nobody is there to deliver them.
use std::path::Path;
use windows::Win32::Storage::CloudFilters::*;
use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL, FILE_BASIC_INFO, FILE_FLAGS_AND_ATTRIBUTES,
};
use windows::core::{GUID, HSTRING, PCWSTR};

/// A folder that Windows takes for one of a service such as OneDrive.
pub struct Cloud(HSTRING);

impl Cloud {
    /// `None` where Windows does not have it.
    pub fn new(p: &Path) -> Option<Cloud> {
        let name = HSTRING::from("Reshell test");
        let r = CF_SYNC_REGISTRATION {
            StructSize: size_of::<CF_SYNC_REGISTRATION>() as u32,
            ProviderName: PCWSTR(name.as_ptr()),
            ProviderVersion: PCWSTR(name.as_ptr()),
            ProviderId: GUID::from_u128(0x5f2b_7f0e_4f0c_4c1e_9b57_2f6d_0a5c_7e11),
            ..Default::default()
        };
        let mut how =
            CF_SYNC_POLICIES { StructSize: size_of::<CF_SYNC_POLICIES>() as u32, ..Default::default() };
        how.Hydration.Primary = CF_HYDRATION_POLICY_FULL;
        how.Population.Primary = CF_POPULATION_POLICY_FULL;
        let at = HSTRING::from(p);
        unsafe { CfRegisterSyncRoot(&at, &r, &how, CF_REGISTER_FLAG_DISABLE_ON_DEMAND_POPULATION_ON_ROOT) }
            .ok()?;
        Some(Cloud(at))
    }
    /// Only online.
    pub fn file(&self, name: &str, size: i64) {
        self.put(name, size, FILE_ATTRIBUTE_NORMAL, CF_PLACEHOLDER_CREATE_FLAG_NONE);
    }
    /// What is in it is only online too, so that Windows would ask the service for it.
    #[allow(dead_code)]
    pub fn folder(&self, name: &str) {
        self.put(name, 0, FILE_ATTRIBUTE_DIRECTORY, CF_PLACEHOLDER_CREATE_FLAG_NONE);
    }
    /// One whose names are all here.
    #[allow(dead_code)]
    pub fn known_folder(&self, name: &str) {
        self.put(name, 0, FILE_ATTRIBUTE_DIRECTORY, CF_PLACEHOLDER_CREATE_FLAG_DISABLE_ON_DEMAND_POPULATION);
    }
    fn put(
        &self,
        name: &str,
        size: i64,
        kind: FILE_FLAGS_AND_ATTRIBUTES,
        flags: CF_PLACEHOLDER_CREATE_FLAGS,
    ) {
        let (name, id) = (HSTRING::from(name), [1u8]);
        // The first second of 2026.
        let time = 134_116_992_000_000_000;
        let one = CF_PLACEHOLDER_CREATE_INFO {
            RelativeFileName: PCWSTR(name.as_ptr()),
            FsMetadata: CF_FS_METADATA {
                BasicInfo: FILE_BASIC_INFO {
                    CreationTime: time,
                    LastAccessTime: time,
                    LastWriteTime: time,
                    ChangeTime: time,
                    FileAttributes: kind.0,
                },
                FileSize: size,
            },
            FileIdentity: id.as_ptr() as _,
            FileIdentityLength: 1,
            Flags: CF_PLACEHOLDER_CREATE_FLAG_MARK_IN_SYNC | flags,
            ..Default::default()
        };
        unsafe { CfCreatePlaceholders(&self.0, &mut [one], CF_CREATE_FLAG_NONE, None) }.unwrap();
    }
}
impl Drop for Cloud {
    fn drop(&mut self) {
        let _ = unsafe { CfUnregisterSyncRoot(&self.0) };
    }
}
