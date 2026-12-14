R"RBICONS(
# Customer icons for the Time app, drawn with a pen in a 100 x 100 box. The display
# (firmware/display/ui/src/time.rs) and the desktop app (timesheet.rs) both read this file, so they always match.
# The order is the icon's number on the wire: only ever add icons at the end.
#   L x,y,x,y..  pen line          T x,y,x,y  thick pen line
#   P x,y,..     closed shape, hatched     F x1,y1,x2,y2  box, hatched with a bright top edge
#   W x1,y1,x2,y2  window (background box with an outline)
#   O x,y,r  disc, hatched     B x,y,r  window disc     C x,y,r  ring     D x,y,r  dot
#   A x,y,r,from,to  arc, degrees clockwise from the right
person: O50,30,16 P18,88,21,72,32,61,50,57,68,61,79,72,82,88
building: F20,14,62,88 F62,42,84,88 W28,24,38,36 W44,24,54,36 W28,46,38,58 W44,46,54,58 W35,70,47,88 L10,88,92,88
briefcase: L38,30,38,20,62,20,62,30 F12,30,88,84 L12,54,44,54 L56,54,88,54 W44,48,56,60
house: F22,46,78,88 W42,62,58,88 L68,32,68,18,78,18,78,40 L10,54,50,14,90,54
code: L32,26,10,50,32,74 L68,26,90,50,68,74 L58,18,42,82
pencil: P18,84,24,62,66,20,82,36,40,78 L60,26,76,42 L24,62,40,78 D20,82,4
leaf: P18,84,20,58,30,38,48,24,70,16,88,12,84,34,74,56,56,72,36,80 L18,84,62,40
cup: F18,38,68,84 A68,61,13,270,450 L34,28,30,20,36,12 L52,28,48,20,54,12 L10,90,76,90
camera: F10,30,90,82 L32,30,38,18,62,18,68,30 B50,56,17 O50,56,8 D78,40,3
gear: O50,50,27 T78,50,88,50 T70,70,77,77 T50,78,50,88 T30,70,23,77 T22,50,12,50 T30,30,23,23 T50,22,50,12 T70,30,77,23 B50,50,10
heart: P50,86,18,56,12,38,18,24,32,17,44,22,50,32,56,22,68,17,82,24,88,38,82,56
star: P50,12,60,39,89,40,66,58,74,86,50,70,26,86,34,58,11,40,40,39
bag: A50,38,15,180,360 F18,38,82,88 W40,54,60,60
book: F12,20,48,82 F52,20,88,82 L50,16,50,86 W20,30,40,40 W60,30,80,40
note: L40,72,40,18,80,12,80,64 L40,30,80,24 O30,74,11 O70,66,11
bolt: P58,8,22,56,48,56,38,92,78,40,52,40,62,8
)RBICONS"
