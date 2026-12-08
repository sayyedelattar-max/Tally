# Security and privacy notes

- **Passwords and API keys** live only in the operating system's credential store (Windows Credential Manager). They are never written to the app folder, logs or the playlist index; errors and debug output are scrubbed (covered by tests).
- **The web UI** never receives passwords or stream addresses during normal use. The one deliberate exception is the "Convert / export" panel, which shows links and the login only when the user opens it, masked until the eye button is pressed.
- **Local relay**: listens on 127.0.0.1 only, on a random port, and every request must carry a random 128-bit secret taken from the OS random generator.
- **Content-Security-Policy** limits the UI to its own files; scripts from elsewhere cannot run. Images may load from any HTTPS/HTTP address because providers host logos and posters.
- **No telemetry.** The app only talks to the user's own provider, the XMLTV/M3U addresses the user entered, and the subtitle services (OpenSubtitles, SubDL) when the user searches for subtitles.
- **Only fixed help pages** (OpenSubtitles, SubDL sign-up) can be opened in the browser from the app.

Known limits: the relay's addresses carry the upstream stream address encoded (not encrypted) so the web UI can hand them to the player; the UI is our own code and the CSP blocks foreign scripts, but this is a hardening item.
