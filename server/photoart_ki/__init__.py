# SPDX-License-Identifier: GPL-3.0-or-later
"""PhotoArt-Render-Server: Render-Stufe 3 (Diffusion) hinter einer HTTP-Schnittstelle.

Die App schickt das Foto und ihre Stufe-1-Untermalung, der Server übermalt
die Untermalung mit einem Diffusionsmodell (SDXL + ControlNet für die Konturen
des Fotos) und liefert das Ergebnis zurück. Lokal und in der Cloud läuft
derselbe Server, nur die Adresse unterscheidet sich.
"""

__version__ = "0.4.0"
API_VERSION = 1
