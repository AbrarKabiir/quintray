# Quintray

Converts pictures, videos and sounds on your own Windows PC.

## Privacy

Quintray works without the internet. It never sends your files, their names or anything about you, and it has no telemetry and no update check.

There is one thing that Quintray cannot switch off. Its window is drawn by WebView2, a part of Windows made by Microsoft. WebView2 sometimes connects to Microsoft by itself, to `substrate.office.com`, for its own sign-in feature. The connection is encrypted, so we cannot see what it contains. WebView2 draws the window, so it knows the names and small previews on the screen. We have no sign that it sends them, but we cannot prove that it does not. Everything works without this connection: if you want to be sure, disconnect from the internet while you use Quintray.
