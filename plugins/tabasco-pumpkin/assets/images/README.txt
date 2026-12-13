Images of TabascoUI

A PNG file here shows in any text of TabascoUI: coin.png is the tag
<img:coin>. heart.png is an example, <img:heart>; delete it when you do not
need it, it does not come back.

A PNG file needs:
- transparency: save it as RGBA, with an alpha channel;
- at most 256 pixels each way; an image is as tall as its file, and one
  taller than 9 pixels reaches into the lines around it (/ui pack warns);
- a name of lower case letters, digits and _ . -

Players see the images through a resource pack:
1. Put the address where you will host the pack into resource-pack.url in
   config.toml and run /ui reload.
2. Run /ui pack. It writes the pack into pack/; pack/README.txt says what
   comes next.

Each image keeps its character in pack/glyphs.json, so a new image moves no
other one: a player with the old pack misses only the new image. After any
change here run /ui pack again and host the new file.
