.syntax unified
.arm
.section .start,"ax"
.global _start
_start:
    b boot
    .org 0xa0
    .ascii "LEOLOCKTRIAL"
    .ascii "LLTE00"
    .byte 0x96
    .org 0xc0
boot:
    ldr sp, =0x03007f00
    b run
