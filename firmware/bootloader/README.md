# bootloader.bin

The second-stage bootloader of ESP-IDF v5.5.2 (Apache-2.0, see
THIRD_PARTY_NOTICES.md), built from its unmodified source with this
`sdkconfig.defaults`:

```text
CONFIG_IDF_TARGET="esp32s3"
CONFIG_ESPTOOLPY_FLASHMODE_DIO=y
CONFIG_ESPTOOLPY_FLASHFREQ_40M=y
CONFIG_ESPTOOLPY_FLASHSIZE_16MB=y
# CONFIG_BOOTLOADER_FLASH_XMC_SUPPORT is not set
CONFIG_ESP_CONSOLE_USB_SERIAL_JTAG=y
```

It is here because it is the one that was tested on the real board. The one
that espflash brings along was not tried.
