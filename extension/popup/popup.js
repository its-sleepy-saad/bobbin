const $ = (id) => document.getElementById(id);
function refresh() {
  chrome.runtime.sendMessage({ type: "status?" }, (r) => {
    const on = r && r.paired;
    $("st").classList.toggle("on", !!on);
    $("stt").textContent = on ? "Connected to the Bobbin app" : r && r.connected ? "App found, waiting for the code" : "Bobbin app isn't running";
    $("pair").style.display = on ? "none" : "block";
  });
}
$("save").onclick = () => {
  const token = $("tok").value.trim();
  if (!token) return;
  chrome.runtime.sendMessage({ type: "pair", token }, () => setTimeout(refresh, 800));
};
refresh();
setInterval(refresh, 1500);
