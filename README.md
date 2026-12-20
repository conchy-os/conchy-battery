# Лимит заряда Xiaomi TM2424

Утилита рассчитана на BIOS XMAPT4B0P0A0A и модуль acpi_call из пакета Void acpi_call-dkms. При другом BIOS утилита отказывается обращаться к контроллеру. Не меняйте права доступа к /proc/acpi/call.

В меню Shell `;power` можно проверить порог и выбрать 60, 80 или 100%. Команды терминала — `conchy-charge status`, `conchy-charge 60`, `conchy-charge 80`, `conchy-charge 100`. Изменения требуют авторизации через polkit.

После успешного чтения установленного порога утилита сохраняет выбор в `/var/lib/conchy-battery/limit`. Команда `status` не меняет этот выбор. В `/run/conchy-battery/confirmed` находится последний прочитанный порог за текущую загрузку. Текущий заряд батареи может оставаться выше порога, пока она не разрядится естественным образом.

## Восстановление по событиям

Постоянного процесса и таймера нет. Каждое событие запускает утилиту один раз. Она считывает порог и записывает выбранное значение в прошивку только при расхождении, затем проверяет результат.

- `/etc/runit/core-services/96-conchy-battery.sh` выполняет `restore` при загрузке Void после монтирования файловых систем.
- `/etc/udev/rules.d/92-conchy-xiaomi.rules` реагирует на изменение состояния сетевого адаптера ADP1.
- `/etc/elogind/system-sleep/95-conchy-battery` и `/etc/zzz.d/resume/95-conchy-battery` восстанавливают порог после пробуждения. На событиях питания и пробуждения утилита ждёт 1,2 секунды, пока контроллер обновляет состояние.

Скрипт `install-events.sh` предназначен для разовой миграции с прежней службы runit на этом ноутбуке. Повторный запуск для обычного использования не требуется. Исходники обработчиков лежат в `hooks/`. Штатное правило conchy-system для sysfs остаётся без изменений.

## Сборка и первая установка

Для Xiaomi Book Pro 14 TM2424 с указанной выше версией BIOS на Void Linux нужны Rust, Cargo, polkit, модуль acpi_call для текущего ядра и notify-send для уведомлений клиента. Перед установкой проверьте, что целевые пути свободны. Выполните в каталоге проекта

```sh
cargo test --locked
cargo build --release --locked
sudo install -Dm755 target/release/conchy-battery /usr/local/bin/conchy-battery
install -Dm755 target/release/conchy-charge "$HOME/.local/bin/conchy-charge"
pkexec /usr/local/bin/conchy-battery status
```

Чтобы выбрать 80% и подключить автоматическое восстановление на этой модели с адаптером ADP1, выполните

```sh
pkexec /usr/local/bin/conchy-battery 80
sudo install -m644 hooks/96-conchy-battery.sh /etc/runit/core-services/
sudo install -m644 hooks/92-conchy-xiaomi.rules /etc/udev/rules.d/
sudo install -Dm755 hooks/95-conchy-battery /etc/elogind/system-sleep/95-conchy-battery
sudo install -Dm755 hooks/95-conchy-battery /etc/zzz.d/resume/95-conchy-battery
sudo udevadm control --reload-rules
```

В каталоге `applications/` лежат необязательные шаблоны для запуска из меню приложений. При использовании Conchy Shell достаточно встроенного меню `;power`.
