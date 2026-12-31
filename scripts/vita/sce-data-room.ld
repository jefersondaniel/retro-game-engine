/* Leaves room between the code segment and the data segment.
 *
 * vita-elf-create writes the module's import tables after the last section of
 * the code segment, and crashes when the data segment, which starts at the
 * next 64 KiB boundary, happens to begin before they end. Moving the location
 * counter here grows no segment: it only makes the boundary far enough away.
 * Added to the linker's own script, which decides everything else. */
SECTIONS
{
  . = . + 0x4000;
}
INSERT AFTER .eh_frame;
