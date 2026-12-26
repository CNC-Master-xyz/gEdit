%SAMPLE G71 *
{n10} {note:Sample pocket}
{n20} * - Roughing
{n30} G30 G17 X+0 Y+0 Z-20 *
{n40} G31 G90 X+100 Y+80 Z+0 *
{n50} T "MILL10" G17 S1500 DR+0,1 *
{n60} G00 G40 G90 X+0 Y+0 Z+50 M3 *
{n70} G01 Z-5 F250 *
{n80} I+10 J+0 *
{n90} G03 X+20 Y+0 DR+ *
{n100} Q10 = (12,5 + 3) * 2 *
{skip}{n110} L1,2 *
{n120} G00 Z+50 M30 *
N99999999 %SAMPLE G71 *
