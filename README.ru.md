# Battery Tray

[English](README.md) · **Русский**

<p align="center"><img src="docs/tray-menu.svg" alt="Battery Tray" width="820"></p>

Маленькая утилита для Windows, macOS и Linux. Живёт в системном трее (на macOS в строке меню) и показывает заряд беспроводных наушников, мышей и геймпадов.

- Иконка в стиле iPhone: батарейка с «пипкой», заполненная по уровню заряда, с процентом внутри. Она показывает самое разряженное устройство из тех, что не заряжаются. Заливка белая (на светлой панели задач чёрная), при 20% и ниже красная, при зарядке зелёная. «–» значит, что данных нет.
- При наведении на иконку появляется подсказка со всеми устройствами. По клику открывается меню: список устройств с источником данных, «Обновить», автозапуск (галочка), «Выход».
- Заряд опрашивается раз в 5 минут в фоновом потоке, между опросами процессор не нагружается. Когда заряд падает ниже 20%, приходит системное уведомление, по одному разу на каждое устройство.
- Язык интерфейса зависит от языка системы: русский или английский.
- Автозапуск: на Windows ключ `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, значение `BatteryTray`; на macOS файл `~/Library/LaunchAgents/io.github.favisya.battery-tray.plist`; на Linux файл `~/.config/autostart/battery-tray.desktop`.

## Установка

### Windows

1. Скачайте `battery-tray.exe` из [Releases](https://github.com/Favisya/battery-tray/releases/latest).
2. Запустите его и нажмите «Да» в окне «Установить Battery Tray?».

Права администратора не нужны. Установщик копирует программу в `%LOCALAPPDATA%\Programs\BatteryTray`, создаёт ярлык в меню «Пуск», включает автозапуск и показывает иконку на панели задач. Чтобы обновить программу, запустите новый exe и согласитесь на обновление. Удалить её можно в «Параметры → Приложения → Battery Tray».
Если нажать «Нет», программа запустится без установки, как portable-версия.

Windows SmartScreen может предупредить о неизвестном издателе, потому что exe не подписан. Нажмите «Подробнее», затем «Выполнить в любом случае».

### macOS

<p align="center">
  <img src="docs/tray-menu-macos.svg" alt="Battery Tray в строке меню macOS с открытым меню" width="820">
</p>

1. Скачайте `battery-tray-macos.dmg` из [Releases](https://github.com/Favisya/battery-tray/releases/latest). Одна сборка для Apple Silicon и Intel, нужна macOS 11 или новее.
2. Откройте образ и перетащите Battery Tray.app в "Программы". То же приложение лежит в релизе архивом `battery-tray-macos.zip`.
3. Запустите. Иконка появится в строке меню, в Dock её нет. Автозапуск включается в меню иконки: "Запускать при входе в систему".

Приложение не нотаризовано Apple, поэтому первый запуск macOS заблокирует. Откройте "Системные настройки -> Конфиденциальность и безопасность" и нажмите "Всё равно открыть". Второй вариант: один раз выполнить `xattr -dr com.apple.quarantine "/Applications/Battery Tray.app"`.

Уведомления о низком заряде приходят от имени "Редактора скриптов": так их может показывать неподписанное приложение. Если уведомлений нет, проверьте командой `"/Applications/Battery Tray.app/Contents/MacOS/battery-tray" --notify-test` и посмотрите, не включён ли режим "Не беспокоить".

### Linux (Ubuntu, Kubuntu, Fedora, Arch; KDE, GNOME, XFCE и другие)

<p align="center">
  <img src="docs/tray-menu-linux.svg" alt="Battery Tray на панели KDE Plasma с открытым меню" width="820">
</p>

В [Releases](https://github.com/Favisya/battery-tray/releases/latest) три сборки, все для x86_64:

| Файл | Для чего | USB-донглы |
|---|---|---|
| `battery-tray_amd64.deb` | Ubuntu, Debian, Mint, Pop!_OS | udev-правило ставится вместе с пакетом |
| `battery-tray-x86_64.AppImage` | любой дистрибутив, один файл без установки | правило нужно поставить вручную |
| `battery-tray-linux-x86_64.tar.gz` | любой дистрибутив, установка в домашнюю папку | `./install.sh --udev` |

**.deb**

```bash
sudo apt install ./battery-tray_amd64.deb
```

Запустите Battery Tray из меню приложений и включите в меню иконки "Запускать при входе в систему". USB-донглы после установки один раз переподключите, чтобы к ним применилось udev-правило.

**AppImage**

```bash
chmod +x battery-tray-x86_64.AppImage
./battery-tray-x86_64.AppImage
```

Автозапуск запускает именно этот файл AppImage, поэтому держите его в постоянном месте, например в `~/Applications`. Bluetooth-устройства работают сразу. Для USB-донглов возьмите правило из архива tar.gz: `sudo cp 70-battery-tray.rules /etc/udev/rules.d/ && sudo udevadm control --reload`, потом переподключите донгл.

**tar.gz**

```bash
tar -xzf battery-tray-linux-x86_64.tar.gz
cd battery-tray-linux-x86_64
./install.sh --udev
```

Скрипт кладёт программу в `~/.local/bin`, добавляет её в меню приложений и включает автозапуск. Root не нужен, кроме ключа `--udev`: он через `sudo` ставит udev-правило, чтобы ваш пользователь мог читать USB-донглы Logitech, Razer, ASUS, SteelSeries, Corsair и HyperX. После этого донгл нужно переподключить. Удаление: `./install.sh --uninstall`.

Иконка работает по протоколу StatusNotifierItem через D-Bus, поэтому программе не нужны GTK и другие системные библиотеки.

| Окружение | Иконка в трее |
|---|---|
| KDE Plasma 5 и 6, XFCE, Cinnamon, MATE, Budgie, LXQt | работает сразу |
| Ubuntu (GNOME) | работает: в Ubuntu расширение AppIndicator стоит по умолчанию |
| GNOME в Fedora, Arch, Debian | нужно расширение [AppIndicator and KStatusNotifierItem Support](https://extensions.gnome.org/extension/615/appindicator-support/) |
| Sway, Hyprland | нужна панель с треем, например waybar с модулем `tray` |

В KDE меню открывается правой кнопкой, левая показывает подсказку.

Если Bluetooth-гарнитура не показывает заряд, включите `Experimental = true` в секции `[General]` файла `/etc/bluetooth/main.conf` и перезапустите Bluetooth: старые версии BlueZ без этого не передают заряд гарнитур.

## Сборка

```bash
cargo build --release
```

Получается один файл `target/release/battery-tray` (на Windows `battery-tray.exe` без консольного окна). Нужен Rust 1.89 или новее, а ещё:
- Windows: MSVC toolchain и Visual Studio Build Tools с компонентом "Разработка классических приложений на C++";
- macOS: Xcode Command Line Tools (`xcode-select --install`);
- Linux: больше ничего, все зависимости на чистом Rust.

Пакеты:
- macOS: `packaging/macos/bundle.sh target/release/battery-tray 0.2.0 dist` собирает из бинарника Battery Tray.app, а `packaging/macos/dmg.sh "dist/Battery Tray.app" dist/battery-tray-macos.dmg` упаковывает его в образ диска;
- Linux .deb: `cargo install cargo-deb`, затем `cargo deb`;
- Linux AppImage: `packaging/linux/appimage.sh`, версии appimagetool и runtime закреплены в workflow.

Ключи командной строки:
- `--install [--quiet]` и `--uninstall [--quiet]` (только Windows) устанавливают и удаляют программу без вопросов, если указан `--quiet`;
- `--dump [out.txt]` один раз опрашивает устройства и печатает результат или пишет его в файл;
- `--notify-test` (macOS и Linux) показывает пробное уведомление о низком заряде;
- `--autostart on|off` включает или выключает автозапуск, как пункт меню;
- `--preview out.bmp` рисует иконки для разных уровней заряда и размеров;
- `--write-ico assets/icon.ico` заново генерирует иконку exe.

GitHub Actions собирает программу под Windows, macOS и Linux при каждом push. Когда пушится тег `v*`, в релиз сами попадают exe, .dmg и .zip для macOS, .deb, AppImage и tar.gz для Linux.
Отладка HID-протоколов: `cargo run --example hidprobe -- list <vid>`.

## Что поддерживается

HID-донглы (Razer, Logitech, ASUS, SteelSeries, Corsair, HyperX) читаются одинаково на всех трёх системах. Bluetooth берётся из самой ОС, поэтому эта часть на каждой платформе своя.

| Источник | Протокол | Устройства |
|---|---|---|
| Bluetooth через macOS (экспериментально) | `system_profiler SPBluetoothDataType` и ключ `BatteryPercent` в IORegistry | AirPods и Beats (показывается наушник с меньшим зарядом), Magic Mouse, Keyboard, Trackpad, Bluetooth-гарнитуры, чей заряд видит macOS |
| UPower на Linux (экспериментально) | `org.freedesktop.UPower` через D-Bus, те же данные, что у виджета батареи в KDE и GNOME | Bluetooth-гарнитуры и BLE-устройства через BlueZ, Logitech через драйвер ядра `hid-logitech-hidpp`, геймпады PlayStation, Nintendo, Xbox (xpadneo) |
| Bluetooth через Windows | PnP-свойство `{104EA319-6EE2-4701-BD47-8DDBF425BBE5} 2` (DEVPKEY_Bluetooth_Battery) | Классические BT-наушники и гарнитуры с HFP (AirPods, Sony, JBL и т. д.), BLE-устройства, заряд которых Windows читает сама (например, Xbox Wireless Controller) |
| Bluetooth LE | GATT Battery Service 0x180F, характеристика 0x2A19, через WinRT | Любые подключённые BLE-устройства со стандартным Battery Service (мыши, клавиатуры, наушники) |
| Logitech | HID++ 2.0: фичи 0x1004 Unified Battery, 0x1000 Battery Status, 0x1001 Battery Voltage; имя из 0x0005 | Приёмники Unifying, Lightspeed и Bolt (до 6 устройств на приёмник), проводные и подключённые напрямую устройства HID++ |
| Razer | 90-байтные feature-репорты Synapse (класс 0x07: 0x80 заряд, 0x84 зарядка), transaction id 0x1F/0x3F/0xFF | Беспроводные мыши, клавиатуры и гарнитуры Razer с донглом (VID 1532) |
| ASUS ROG | Vendor-репорт 0xCC: `CC 12 09` → `CC 12 09 00 00 <процент>`, `CC 12 08` → зарядка, `FF AA` → гарнитура не на связи | ROG Delta II (донгл 2.4 ГГц, 0B05:1AFA), проверено |
| HyperX (экспериментально) | Протоколы из HeadsetControl | Cloud Flight (0951:16C4/1723), Cloud Alpha Wireless (03F0:098D), Cloud II Wireless (03F0:0696/018B, 0951:1718), Cloud Alpha 2 Wireless (03F0:08BE) |
| SteelSeries (экспериментально) | `06 18` (Arctis 7/7P/7X), `00 B0` (Arctis Nova 7) | Arctis 7 2017/2019, 7P, 7X, семейство Nova 7 |
| Corsair (экспериментально) | `C9 64` | VOID Wireless, VOID PRO, VOID RGB Elite Wireless |

«Экспериментально» значит, что протокол взят из открытых проектов (HeadsetControl, openrazer, Solaar), но на реальном устройстве не проверялся.
На реальных устройствах проверены: Razer Viper V3 Pro (донгл 1532:00C1), ASUS ROG Delta II, Xbox Wireless Controller по Bluetooth LE.
Пока мышь Razer спит или гарнитура выключена, их нет в списке: донгл не может узнать заряд.

## Как добавить устройство

HID-драйверы лежат в `src/sources/hid/`. Каждый реализует трейт `Driver`: метод `supports(vid, pid)` и метод `read(api, interfaces)`, который возвращает `Vec<Reading>`. Новый драйвер нужно добавить в список в `drivers()` в файле `src/sources/hid/mod.rs`.
