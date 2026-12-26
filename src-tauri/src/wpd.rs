use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub id: String,
    pub name: String,
    pub manufacturer: Option<String>,
    pub mount_path: Option<String>,
    pub is_wpd: bool,
    pub is_connected: bool,
    pub total_space_bytes: Option<u64>,
    pub free_space_bytes: Option<u64>,
    pub battery_level: Option<u32>,
}

#[cfg(windows)]
mod platform {
    use super::DeviceInfo;
    use crate::sync_engine::{file_kind, DiscoveredMediaFile, SourceScan};
    use chrono::{TimeZone, Utc};
    use std::collections::HashSet;
    use std::io::{self, BufReader, Read};
    use std::ptr::null_mut;
    use windows::core::{HSTRING, PWSTR};
    use windows::Win32::Devices::PortableDevices::*;
    use windows::Win32::Foundation::{PROPERTYKEY, SYSTEMTIME};
    use windows::Win32::Storage::FileSystem::{
        GetDiskFreeSpaceExW, GetDriveTypeW, GetVolumeInformationW,
    };
    use windows::Win32::System::Com::StructuredStorage::{
        PropVariantClear, PropVariantToFileTime, PropVariantToStringAlloc, PROPVARIANT,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IStream,
        CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, STGM_READ,
    };
    use windows::Win32::System::Variant::{VariantTimeToSystemTime, PSTF_UTC, VT_DATE};
    use windows::Win32::System::WindowsProgramming::DRIVE_REMOVABLE;

    struct ComApartment;

    impl ComApartment {
        fn enter() -> windows::core::Result<Self> {
            unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
            Ok(Self)
        }
    }

    impl Drop for ComApartment {
        fn drop(&mut self) {
            unsafe { CoUninitialize() };
        }
    }

    fn take_string(value: PWSTR) -> windows::core::Result<String> {
        if value.is_null() {
            return Ok(String::new());
        }
        unsafe {
            let result = value.to_string();
            CoTaskMemFree(Some(value.0.cast()));
            result.map_err(Into::into)
        }
    }

    fn enumerate_phones() -> windows::core::Result<Vec<DeviceInfo>> {
        let _apartment = ComApartment::enter()?;
        let manager: IPortableDeviceManager =
            unsafe { CoCreateInstance(&PortableDeviceManager, None, CLSCTX_INPROC_SERVER)? };
        unsafe { manager.RefreshDeviceList()? };
        let mut count = 0;
        unsafe { manager.GetDevices(null_mut(), &mut count)? };
        if count == 0 {
            return Ok(Vec::new());
        }
        let mut ids = vec![PWSTR::null(); count as usize];
        let result = unsafe { manager.GetDevices(ids.as_mut_ptr(), &mut count) };
        let ids: Vec<_> = ids.into_iter().map(take_string).collect();
        result?;
        ids.into_iter()
            .filter_map(|id| {
                let id = match id {
                    Ok(id) if id.is_empty() => return None,
                    Ok(id) => id,
                    Err(error) => return Some(Err(error)),
                };
                let pnp = HSTRING::from(&id);
                let mut capacity = 0;
                let name = unsafe {
                    let _ = manager.GetDeviceFriendlyName(&pnp, PWSTR::null(), &mut capacity);
                    let mut buffer = vec![0u16; capacity as usize];
                    if capacity > 0
                        && manager
                            .GetDeviceFriendlyName(&pnp, PWSTR(buffer.as_mut_ptr()), &mut capacity)
                            .is_ok()
                    {
                        String::from_utf16_lossy(
                            &buffer[..buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len())],
                        )
                    } else {
                        "USB phone or camera".into()
                    }
                };
                Some(Ok(DeviceInfo {
                    id,
                    name,
                    manufacturer: None,
                    mount_path: None,
                    is_wpd: true,
                    is_connected: true,
                    total_space_bytes: None,
                    free_space_bytes: None,
                    battery_level: None,
                }))
            })
            .collect()
    }

    pub fn get_connected_devices() -> Result<Vec<DeviceInfo>, String> {
        let mut devices = enumerate_phones()
            .map_err(|error| format!("Windows could not list USB phones: {error}"))?;
        for letter in b'D'..=b'Z' {
            let root = format!("{}:\\", char::from(letter));
            let wide = HSTRING::from(&root);
            let mut serial = 0;
            let mut label = [0u16; 261];
            let mut free = 0;
            let mut total = 0;
            unsafe {
                if GetDriveTypeW(&wide) != DRIVE_REMOVABLE
                    || GetVolumeInformationW(
                        &wide,
                        Some(&mut label),
                        Some(&mut serial),
                        None,
                        None,
                        None,
                    )
                    .is_err()
                {
                    continue;
                }
                GetDiskFreeSpaceExW(&wide, Some(&mut free), Some(&mut total), None).ok();
            }
            let label = String::from_utf16_lossy(
                &label[..label.iter().position(|c| *c == 0).unwrap_or(label.len())],
            );
            devices.push(DeviceInfo {
                id: format!("volume-{serial:08x}-{root}"),
                name: if label.is_empty() {
                    format!("Removable drive ({root})")
                } else {
                    format!("{label} ({root})")
                },
                manufacturer: None,
                mount_path: Some(root),
                is_wpd: false,
                is_connected: true,
                total_space_bytes: (total != 0).then_some(total),
                free_space_bytes: (total != 0).then_some(free),
                battery_level: None,
            });
        }
        Ok(devices)
    }

    pub struct PortableSource {
        content: IPortableDeviceContent,
        device: IPortableDevice,
        _apartment: ComApartment,
    }

    impl PortableSource {
        pub fn open(id: &str) -> windows::core::Result<Self> {
            let apartment = ComApartment::enter()?;
            unsafe {
                let device: IPortableDevice =
                    CoCreateInstance(&PortableDeviceFTM, None, CLSCTX_INPROC_SERVER)?;
                let client: IPortableDeviceValues =
                    CoCreateInstance(&PortableDeviceValues, None, CLSCTX_INPROC_SERVER)?;
                client.SetStringValue(&WPD_CLIENT_NAME, windows::core::w!("SnapHarbor"))?;
                client.SetUnsignedIntegerValue(&WPD_CLIENT_DESIRED_ACCESS, 0x8000_0000)?; // GENERIC_READ
                device.Open(&HSTRING::from(id), &client)?;
                let content = device.Content()?;
                Ok(Self {
                    content,
                    device,
                    _apartment: apartment,
                })
            }
        }

        pub fn battery_level(&self) -> Option<u32> {
            unsafe {
                let keys: IPortableDeviceKeyCollection =
                    CoCreateInstance(&PortableDeviceKeyCollection, None, CLSCTX_INPROC_SERVER)
                        .ok()?;
                keys.Add(&WPD_DEVICE_POWER_LEVEL).ok()?;
                self.content
                    .Properties()
                    .ok()?
                    .GetValues(WPD_DEVICE_OBJECT_ID, &keys)
                    .ok()?
                    .GetUnsignedIntegerValue(&WPD_DEVICE_POWER_LEVEL)
                    .ok()
                    .filter(|level| *level <= 100)
            }
        }

        pub fn scan(
            &self,
            observe: &mut impl FnMut(&DiscoveredMediaFile),
            cancelled: &impl Fn() -> bool,
        ) -> Result<SourceScan, String> {
            let properties = unsafe { self.content.Properties() }.map_err(|e| e.to_string())?;
            let keys: IPortableDeviceKeyCollection = unsafe {
                CoCreateInstance(&PortableDeviceKeyCollection, None, CLSCTX_INPROC_SERVER)
            }
            .map_err(|e| e.to_string())?;
            for key in [
                WPD_OBJECT_CONTENT_TYPE,
                WPD_OBJECT_NAME,
                WPD_OBJECT_ORIGINAL_FILE_NAME,
                WPD_FUNCTIONAL_OBJECT_CATEGORY,
                WPD_OBJECT_SIZE,
                WPD_OBJECT_DATE_CREATED,
                WPD_OBJECT_DATE_MODIFIED,
                WPD_OBJECT_PERSISTENT_UNIQUE_ID,
            ] {
                unsafe { keys.Add(&key) }.map_err(|e| e.to_string())?;
            }
            let mut scan = SourceScan::default();
            let mut pending = vec![("DEVICE".to_owned(), String::new())];
            let mut visited = HashSet::new();
            let mut found_storage = false;
            'folders: while let Some((parent, path)) = pending.pop() {
                if cancelled() {
                    break;
                }
                let mut children = Vec::new();
                let objects = match unsafe {
                    self.content.EnumObjects(
                        0,
                        &HSTRING::from(&parent),
                        None::<&IPortableDeviceValues>,
                    )
                } {
                    Ok(objects) => objects,
                    Err(error) => {
                        scan.report_error(format!("Cannot list {path}: {error}"));
                        continue;
                    }
                };
                loop {
                    let mut ids = [PWSTR::null(); 32];
                    let mut count = 0;
                    let result = unsafe { objects.Next(&mut ids, &mut count) };
                    let ids: Vec<_> = ids.into_iter().map(take_string).collect();
                    if let Err(error) = result.ok() {
                        scan.report_error(format!("Cannot list {path}: {error}"));
                        break;
                    }
                    if count == 0 {
                        break;
                    }
                    for id in ids.into_iter().take(count as usize) {
                        if cancelled() {
                            break 'folders;
                        }
                        let id = id.map_err(|e| e.to_string())?;
                        if id.is_empty() || !visited.insert(id.clone()) {
                            continue;
                        }
                        let values =
                            match unsafe { properties.GetValues(&HSTRING::from(&id), &keys) } {
                                Ok(values) => values,
                                Err(error) => {
                                    scan.report_error(format!(
                                        "Cannot read metadata in {path}: {error}"
                                    ));
                                    continue;
                                }
                            };
                        let kind = unsafe { values.GetGuidValue(&WPD_OBJECT_CONTENT_TYPE) }.ok();
                        let name = string_value(&values, &WPD_OBJECT_ORIGINAL_FILE_NAME)
                            .or_else(|| string_value(&values, &WPD_OBJECT_NAME));
                        if kind == Some(WPD_CONTENT_TYPE_FOLDER)
                            || kind == Some(WPD_CONTENT_TYPE_FUNCTIONAL_OBJECT)
                        {
                            if kind == Some(WPD_CONTENT_TYPE_FUNCTIONAL_OBJECT) {
                                let category =
                                    unsafe { values.GetGuidValue(&WPD_FUNCTIONAL_OBJECT_CATEGORY) }
                                        .ok();
                                if category.is_some()
                                    && category != Some(WPD_FUNCTIONAL_CATEGORY_STORAGE)
                                {
                                    continue;
                                }
                            }
                            found_storage = true;
                            children.push((
                                id,
                                format!("{path}/{}", name.as_deref().unwrap_or("Storage")),
                            ));
                            continue;
                        }
                        let Some(name) = name else {
                            scan.report_error(format!("A file in {path} has no readable name"));
                            continue;
                        };
                        let (is_media, is_video) = file_kind(&name);
                        if !is_media {
                            continue;
                        }
                        let size =
                            unsafe { values.GetUnsignedLargeIntegerValue(&WPD_OBJECT_SIZE) }.ok();
                        let modified = date_value(&values, &WPD_OBJECT_DATE_MODIFIED);
                        let created_at = date_value(&values, &WPD_OBJECT_DATE_CREATED)
                            .or_else(|| modified.clone());
                        let persistent_id = string_value(&values, &WPD_OBJECT_PERSISTENT_UNIQUE_ID);
                        let fingerprint = persistent_id.as_ref().and(size).and(modified);
                        let source_path = match &persistent_id {
                            Some(persistent) => format!("{path}/{name}#{persistent}"),
                            None => format!("{path}/{name}#{id}"),
                        };
                        let file = DiscoveredMediaFile {
                            name,
                            source_path,
                            source_folder: path.trim_start_matches('/').to_owned(),
                            file_size_bytes: size.unwrap_or(0),
                            created_at,
                            is_video,
                            is_media,
                            is_synced: false,
                            expected_size: size,
                            fingerprint,
                            object_id: Some(id),
                            persistent_id,
                        };
                        observe(&file);
                        scan.files.push(file);
                    }
                }
                children.sort_by_key(|(_, path)| {
                    let name = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
                    match name.as_str() {
                        "camera" | "dcim" | "download" | "downloads" => 2,
                        "pictures" | "movies" | "whatsapp" | "whatsapp images"
                        | "whatsapp video" => 1,
                        _ => 0,
                    }
                });
                pending.extend(children);
            }
            if !cancelled() && !found_storage && scan.files.is_empty() {
                return Err("No storage is accessible. Unlock the device and select File transfer or Trust This Computer.".into());
            }
            Ok(scan)
        }

        pub fn thumbnail_object(&self, file: &DiscoveredMediaFile) -> Option<String> {
            if let Some(persistent) = &file.persistent_id {
                if let Some(id) = self.resolve_persistent_id(persistent) {
                    return Some(id);
                }
            }
            let id = file.object_id.as_deref()?;
            // Some phones cannot resolve persistent IDs. Validate the object in this session before using it.
            let values = unsafe {
                let keys: IPortableDeviceKeyCollection =
                    CoCreateInstance(&PortableDeviceKeyCollection, None, CLSCTX_INPROC_SERVER)
                        .ok()?;
                for key in [
                    WPD_OBJECT_PERSISTENT_UNIQUE_ID,
                    WPD_OBJECT_ORIGINAL_FILE_NAME,
                    WPD_OBJECT_NAME,
                    WPD_OBJECT_SIZE,
                ] {
                    keys.Add(&key).ok()?;
                }
                self.content
                    .Properties()
                    .ok()?
                    .GetValues(&HSTRING::from(id), &keys)
                    .ok()?
            };
            let valid = if let Some(persistent) = &file.persistent_id {
                string_value(&values, &WPD_OBJECT_PERSISTENT_UNIQUE_ID).as_ref() == Some(persistent)
            } else {
                let name = string_value(&values, &WPD_OBJECT_ORIGINAL_FILE_NAME)
                    .or_else(|| string_value(&values, &WPD_OBJECT_NAME));
                name.as_deref() == Some(&file.name)
                    && file.expected_size.is_some()
                    && unsafe { values.GetUnsignedLargeIntegerValue(&WPD_OBJECT_SIZE) }.ok()
                        == file.expected_size
            };
            valid.then(|| id.to_owned())
        }

        fn resolve_persistent_id(&self, id: &str) -> Option<String> {
            unsafe {
                let entries: IPortableDevicePropVariantCollection = CoCreateInstance(
                    &PortableDevicePropVariantCollection,
                    None,
                    CLSCTX_INPROC_SERVER,
                )
                .ok()?;
                let values: IPortableDeviceValues =
                    CoCreateInstance(&PortableDeviceValues, None, CLSCTX_INPROC_SERVER).ok()?;
                values
                    .SetStringValue(&WPD_OBJECT_PERSISTENT_UNIQUE_ID, &HSTRING::from(id))
                    .ok()?;
                let mut input = values.GetValue(&WPD_OBJECT_PERSISTENT_UNIQUE_ID).ok()?;
                let added = entries.Add(&input);
                let _ = PropVariantClear(&mut input);
                added.ok()?;
                let ids = self
                    .content
                    .GetObjectIDsFromPersistentUniqueIDs(&entries)
                    .ok()?;
                let mut value = PROPVARIANT::default();
                // GetAt writes the value even though this binding declares a const pointer.
                ids.GetAt(0, &raw mut value).ok()?;
                let result = PropVariantToStringAlloc(&value).and_then(take_string);
                let _ = PropVariantClear(&mut value);
                result.ok().filter(|id| !id.is_empty())
            }
        }

        pub fn thumbnail_reader(&self, id: &str) -> io::Result<Box<dyn Read>> {
            self.resource_reader(id, &WPD_RESOURCE_THUMBNAIL)
        }

        pub fn reader(&self, id: &str) -> io::Result<Box<dyn Read>> {
            self.resource_reader(id, &WPD_RESOURCE_DEFAULT)
        }

        fn resource_reader(&self, id: &str, key: &PROPERTYKEY) -> io::Result<Box<dyn Read>> {
            let mut stream = None;
            let mut buffer_size = 0;
            unsafe {
                self.content.Transfer().and_then(|resources| {
                    resources.GetStream(
                        &HSTRING::from(id),
                        key,
                        STGM_READ.0,
                        &mut buffer_size,
                        &mut stream,
                    )
                })
            }
            .map_err(io::Error::other)?;
            stream
                .map(|stream| {
                    let capacity = (buffer_size as usize).clamp(256 * 1024, 16 * 1024 * 1024);
                    Box::new(BufReader::with_capacity(capacity, PortableReader(stream)))
                        as Box<dyn Read>
                })
                .ok_or_else(|| io::Error::other("The device did not open a readable file stream"))
        }
    }

    impl Drop for PortableSource {
        fn drop(&mut self) {
            unsafe { self.device.Close() }.ok();
        }
    }

    fn string_value(values: &IPortableDeviceValues, key: &PROPERTYKEY) -> Option<String> {
        let value = unsafe { values.GetStringValue(key) }.ok()?;
        take_string(value).ok().filter(|value| !value.is_empty())
    }

    fn date_value(values: &IPortableDeviceValues, key: &PROPERTYKEY) -> Option<String> {
        unsafe {
            let mut value = values.GetValue(key).ok()?;
            let variant = &*value.Anonymous.Anonymous;
            let date = if variant.vt == VT_DATE {
                let mut time = SYSTEMTIME::default();
                if VariantTimeToSystemTime(variant.Anonymous.date, &mut time) != 0 {
                    Utc.with_ymd_and_hms(
                        i32::from(time.wYear),
                        u32::from(time.wMonth),
                        u32::from(time.wDay),
                        u32::from(time.wHour),
                        u32::from(time.wMinute),
                        u32::from(time.wSecond),
                    )
                    .single()
                    .map(|date| {
                        date + chrono::Duration::milliseconds(i64::from(time.wMilliseconds))
                    })
                } else {
                    None
                }
            } else {
                PropVariantToFileTime(&value, PSTF_UTC)
                    .ok()
                    .and_then(|time| {
                        let ticks =
                            (i64::from(time.dwHighDateTime) << 32) | i64::from(time.dwLowDateTime);
                        let seconds = ticks / 10_000_000 - 11_644_473_600;
                        Utc.timestamp_opt(seconds, (ticks.rem_euclid(10_000_000) * 100) as u32)
                            .single()
                    })
            };
            let _ = PropVariantClear(&mut value);
            date.filter(|date| date.timestamp() > 0)
                .map(|date| date.to_rfc3339())
        }
    }

    struct PortableReader(IStream);

    impl Read for PortableReader {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            let mut read = 0;
            let limit = buffer.len().min(u32::MAX as usize) as u32;
            unsafe {
                self.0
                    .Read(buffer.as_mut_ptr().cast(), limit, Some(&mut read))
            }
            .ok()
            .map_err(io::Error::other)?;
            if read > limit {
                return Err(io::Error::other("Invalid byte count from the device"));
            }
            Ok(read as usize)
        }
    }
}

#[cfg(windows)]
pub use platform::{get_connected_devices, PortableSource};

#[cfg(not(windows))]
pub fn get_connected_devices() -> Result<Vec<DeviceInfo>, String> {
    Ok(Vec::new())
}
