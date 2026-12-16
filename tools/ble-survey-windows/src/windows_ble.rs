//! The part that talks to Windows. There is no call in it that writes to a device.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::sleep;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use windows::Devices::Bluetooth::Advertisement::{
    BluetoothLEAdvertisementReceivedEventArgs, BluetoothLEAdvertisementWatcher, BluetoothLEAdvertisementWatcherStatus,
    BluetoothLEScanningMode,
};
use windows::Devices::Bluetooth::GenericAttributeProfile::{
    GattCharacteristic, GattCharacteristicProperties, GattCommunicationStatus, GattDeviceService,
};
use windows::Devices::Bluetooth::{
    BluetoothAdapter, BluetoothAddressType, BluetoothCacheMode, BluetoothConnectionStatus, BluetoothLEDevice,
};
use windows::Devices::Radios::RadioState;
use windows::Foundation::TypedEventHandler;
use windows::Storage::Streams::{DataReader, IBuffer};
use windows::core::Result;

use crate::text;

/// What was heard of one device. Names, data and services often arrive in different packets.
#[derive(Debug, Default, Clone)]
struct Heard {
    name: String,
    signal: i16,
    connectable: bool,
    kind: BluetoothAddressType,
    services: Vec<String>,
    maker: BTreeMap<String, String>,
    sections: BTreeMap<String, String>,
}

fn explain(error: &windows::core::Error) -> String {
    format!("Windows reports: {} ({:#010x})", error.message(), error.code().0)
}

fn bytes(buffer: &IBuffer) -> Result<Vec<u8>> {
    let mut bytes = vec![0; buffer.Length()? as usize];
    DataReader::FromBuffer(buffer)?.ReadBytes(&mut bytes)?;
    Ok(bytes)
}

/// Why no search can work now, in words the person can act on.
fn adapter_problem() -> Option<String> {
    let adapter = BluetoothAdapter::GetDefaultAsync().and_then(|found| found.join());
    // Windows answers "no adapter" with success and nothing, which arrives here as an error.
    let Ok(adapter) = adapter else {
        return Some("this computer has no Bluetooth adapter, or no permission to use it".to_owned());
    };
    if !adapter.IsLowEnergySupported().unwrap_or(true) {
        return Some("the Bluetooth adapter does not support Low Energy".to_owned());
    }
    let state = adapter
        .GetRadioAsync()
        .and_then(|radio| radio.join())
        .and_then(|radio| radio.State());
    (state.is_ok_and(|state| state != RadioState::On)).then(|| "Bluetooth is switched off in Windows".to_owned())
}

fn listen(heard: &mut Heard, event: &BluetoothLEAdvertisementReceivedEventArgs) -> Result<()> {
    heard.signal = event.RawSignalStrengthInDBm()?;
    heard.connectable |= event.IsConnectable().unwrap_or(false);
    heard.kind = event.BluetoothAddressType().unwrap_or_default();
    let packet = event.Advertisement()?;
    let name = packet.LocalName()?.to_string();
    if !name.is_empty() {
        heard.name = name;
    }
    for service in packet.ServiceUuids()? {
        let service = text::uuid(service.to_u128());
        if !heard.services.contains(&service) {
            heard.services.push(service);
        }
    }
    for data in packet.ManufacturerData()? {
        heard
            .maker
            .insert(format!("{:#06x}", data.CompanyId()?), text::hex(&bytes(&data.Data()?)?));
    }
    for section in packet.DataSections()? {
        heard.sections.insert(
            format!("{:#04x}", section.DataType()?),
            text::hex(&bytes(&section.Data()?)?),
        );
    }
    Ok(())
}

/// Listens until the time is over, or until `enough` was heard.
fn search(time: Duration, enough: Option<u64>) -> std::result::Result<BTreeMap<u64, Heard>, String> {
    if let Some(problem) = adapter_problem() {
        return Err(problem);
    }
    let found: Arc<Mutex<BTreeMap<u64, Heard>>> = Arc::default();
    let watching = || -> Result<()> {
        let watcher = BluetoothLEAdvertisementWatcher::new()?;
        watcher.SetScanningMode(BluetoothLEScanningMode::Active)?;
        let shared = Arc::clone(&found);
        let token = watcher.Received(&TypedEventHandler::new(
            move |_, event: windows::core::Ref<'_, BluetoothLEAdvertisementReceivedEventArgs>| {
                if let Some(event) = event.as_ref() {
                    let mut devices = shared.lock().unwrap_or_else(PoisonError::into_inner);
                    listen(devices.entry(event.BluetoothAddress()?).or_default(), event)?;
                }
                Ok(())
            },
        ))?;
        watcher.Start()?;
        let end = Instant::now() + time;
        while Instant::now() < end {
            sleep(Duration::from_millis(100));
            let heard = |address| {
                found
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .contains_key(&address)
            };
            if enough.is_some_and(heard) || watcher.Status()? == BluetoothLEAdvertisementWatcherStatus::Aborted {
                break;
            }
        }
        watcher.Stop()?;
        watcher.RemoveReceived(token)
    };
    watching().map_err(|error| explain(&error))?;
    let found = found.lock().unwrap_or_else(PoisonError::into_inner);
    Ok(found.clone())
}

fn describe(address: u64, heard: &Heard) -> Value {
    json!({
        "address": text::address(address),
        "address type": if heard.kind == BluetoothAddressType::Random { "random" } else { "public" },
        "name": heard.name,
        "signal": heard.signal,
        "connectable": heard.connectable,
        "services": heard.services,
        "maker's data": heard.maker,
        "sections": heard.sections,
    })
}

pub fn scan(time: Duration) -> std::result::Result<Vec<Value>, String> {
    let mut found: Vec<_> = search(time, None)?.into_iter().collect();
    found.sort_by_key(|(_, heard)| -heard.signal);
    Ok(found.iter().map(|(address, heard)| describe(*address, heard)).collect())
}

fn read(characteristic: &GattCharacteristic) -> Result<std::result::Result<Vec<u8>, String>> {
    let answer = characteristic
        .ReadValueWithCacheModeAsync(BluetoothCacheMode::Uncached)?
        .join()?;
    let status = answer.Status()?;
    if status == GattCommunicationStatus::Success {
        Ok(Ok(bytes(&answer.Value()?)?))
    } else {
        Ok(Err(refusal(status)))
    }
}

fn refusal(status: GattCommunicationStatus) -> String {
    match status {
        GattCommunicationStatus::Unreachable => "the device does not answer",
        GattCommunicationStatus::ProtocolError => "the device refuses",
        GattCommunicationStatus::AccessDenied => "Windows or another program denies access",
        _ => "unknown answer",
    }
    .to_owned()
}

fn characteristics(service: &GattDeviceService) -> Result<Value> {
    let answer = service
        .GetCharacteristicsWithCacheModeAsync(BluetoothCacheMode::Uncached)?
        .join()?;
    if answer.Status()? != GattCommunicationStatus::Success {
        return Ok(json!({ "not readable": refusal(answer.Status()?) }));
    }
    let mut all = Vec::new();
    for characteristic in answer.Characteristics()? {
        let uuid = characteristic.Uuid()?.to_u128();
        let bits = characteristic.CharacteristicProperties()?;
        let mut entry = json!({ "uuid": text::uuid(uuid), "may": text::properties(bits.0) });
        if let Some(name) = text::standard(uuid) {
            entry["standard"] = name.into();
        }
        if bits.contains(GattCharacteristicProperties::Read) {
            match read(&characteristic).unwrap_or_else(|error| Err(explain(&error))) {
                Ok(value) => {
                    entry["value"] = text::hex(&value).into();
                    if let Some(text) = text::readable(&value) {
                        entry["text"] = text.into();
                    }
                }
                Err(problem) => entry["not readable"] = problem.into(),
            }
        }
        all.push(entry);
    }
    Ok(Value::Array(all))
}

/// Everything the device offers. Windows connects by itself when it is asked for services.
fn explore(device: &BluetoothLEDevice) -> Result<std::result::Result<Vec<Value>, String>> {
    let answer = device
        .GetGattServicesWithCacheModeAsync(BluetoothCacheMode::Uncached)?
        .join()?;
    if answer.Status()? != GattCommunicationStatus::Success {
        return Ok(Err(refusal(answer.Status()?)));
    }
    let mut services = Vec::new();
    for service in answer.Services()? {
        let found = characteristics(&service).unwrap_or_else(|error| json!({ "not readable": explain(&error) }));
        services.push(json!({ "uuid": text::uuid(service.Uuid()?.to_u128()), "characteristics": found }));
        // An open service keeps the connection.
        service.Close()?;
    }
    Ok(Ok(services))
}

/// Whether Windows reports no connection any more. Looking creates none.
fn released(address: u64, kind: BluetoothAddressType, time: Duration) -> bool {
    let connected = || -> Result<bool> {
        let device = BluetoothLEDevice::FromBluetoothAddressWithBluetoothAddressTypeAsync(address, kind)?.join()?;
        let connected = device.ConnectionStatus()? == BluetoothConnectionStatus::Connected;
        device.Close()?;
        Ok(connected)
    };
    let end = Instant::now() + time;
    while Instant::now() < end {
        if matches!(connected(), Ok(false)) {
            return true;
        }
        sleep(Duration::from_millis(500));
    }
    false
}

pub fn inspect(address: u64) -> std::result::Result<Value, String> {
    let name = text::address(address);
    let heard = search(Duration::from_secs(15), Some(address))?;
    let Some(heard) = heard.get(&address) else {
        return Err(format!(
            "{name} was not heard; it is off, out of reach, or connected to something else"
        ));
    };
    let open = BluetoothLEDevice::FromBluetoothAddressWithBluetoothAddressTypeAsync(address, heard.kind);
    let device = open.and_then(|device| device.join()).map_err(|error| explain(&error))?;
    let status = device.ConnectionStatus().map_err(|error| explain(&error))?;
    if status == BluetoothConnectionStatus::Connected {
        return Err(format!(
            "{name} is connected: another program uses it. Nothing was changed"
        ));
    }
    let mut result = json!({ "device": describe(address, heard) });
    match explore(&device) {
        Ok(Ok(services)) => result["services"] = services.into(),
        Ok(Err(problem)) => result["problem"] = problem.into(),
        Err(error) => result["problem"] = explain(&error).into(),
    }
    // Closing the last object is all a program can do; Windows ends the connection some seconds later.
    device.Close().map_err(|error| explain(&error))?;
    drop(device);
    result["released"] = released(address, heard.kind, Duration::from_secs(20)).into();
    Ok(result)
}
