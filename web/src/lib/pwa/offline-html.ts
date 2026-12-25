const OFFLINE_PAGE_HTML = `<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover" />
    <meta name="theme-color" content="#1b1b1b" />
    <title>dune</title>
    <style>
      * { box-sizing: border-box; margin: 0; padding: 0; border-radius: 0; }
      html, body {
        height: 100vh;
        background: #1b1b1b;
        color: #ddc7a1;
        font: 14px/1.45 'Scientifica', monospace;
        display: grid;
        place-items: center;
        padding: 24px;
      }
      main {
        width: 100%;
        max-width: 380px;
        background: #282828;
        border-left: 2px solid #ea6962;
        padding: 12px 14px;
      }
      h1 { font-size: 14px; color: #fbf1c7; margin-bottom: 4px; }
      p { font-size: 13px; color: #928374; margin-bottom: 10px; }
      button {
        font: inherit;
        padding: 3px 10px;
        border: 0;
        background: #443840;
        color: #fbf1c7;
        cursor: pointer;
      }
      button:hover { background: #d3869b; color: #1b1b1b; }
    </style>
  </head>
  <body>
    <main>
      <h1 id="title">Cannot reach the dune server</h1>
      <p id="desc">The server may be offline. Try again in a moment.</p>
      <button type="button" onclick="location.reload()">Try again</button>
    </main>
    <script>
      if (!navigator.onLine) {
        document.getElementById('title').textContent = 'You are offline';
        document.getElementById('desc').textContent = 'Check your connection and try again.';
      }
    </script>
  </body>
</html>`;

export function buildOfflineResponse(): Response {
  return new Response(OFFLINE_PAGE_HTML, {
    status: 503,
    headers: { 'content-type': 'text/html; charset=utf-8' },
  });
}
