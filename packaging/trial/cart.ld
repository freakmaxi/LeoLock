ENTRY(_start)
SECTIONS {
  . = 0x08000000;
  .text : { *(.start) *(.text*) *(.rodata*) }
  /DISCARD/ : { *(.ARM.exidx*) *(.comment*) }
}
