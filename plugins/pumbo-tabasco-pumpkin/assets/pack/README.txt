The resource pack of PumboTabasco

/ui pack builds the pack of the images in images/ and writes it here:
- pumbotabasco.zip: the pack. Put it where players can download it, a web
  server or a file host, at the address in resource-pack.url of config.toml.
- files/: the same files loose. A server with a resource pack of its own
  copies them into that pack instead.

/ui pack also prints three keys for the section [resource_pack.java] of
pumpkin.toml:

    enabled = true
    url = "<the address of pumbotabasco.zip>"
    sha1 = "<the SHA-1 of pumbotabasco.zip>"

Set them in place of the ones there and restart the server: Pumpkin offers
the pack to every player who joins. Each /ui pack replaces both, so after a
change in images/ host the new file and set the new sha1.
