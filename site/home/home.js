// The home page (site/home.py): the demo's tabs and the Copy button. The
// page works without it: the tab buttons and Copy stay hidden, and the
// covers are links to the videos.
(function () {
  "use strict";
  // The page itself sets the "js" class in its <head>, before the first paint.

  // Who asked the system for less motion sees only covers, in the tabs and in the
  // bands; a click still enlarges the video, since that is asked for.
  var still = typeof window.matchMedia === "function" &&
    window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  // Tabs: only the active one plays its video; the others show their cover,
  // so the page loads one video, not four.
  var buttons = Array.prototype.slice.call(document.querySelectorAll('[role="tab"]'));
  var panels = buttons.map(function (b) { return document.getElementById(b.getAttribute("aria-controls")); });
  var covers = panels.map(function (p) { return p.querySelector("img").getAttribute("src"); });
  var loaded = false;

  function select(index, focus) {
    buttons.forEach(function (button, i) {
      var on = i === index;
      var img = panels[i].querySelector("img");
      button.setAttribute("aria-selected", on ? "true" : "false");
      button.tabIndex = on ? 0 : -1;
      panels[i].classList.toggle("active", on);
      var src = on && loaded && !still ? panels[i].dataset.gif : covers[i];
      if (img.getAttribute("src") !== src) img.setAttribute("src", src);
    });
    if (focus) buttons[index].focus();
  }

  buttons.forEach(function (button, i) {
    button.hidden = false;
    button.addEventListener("click", function () { select(i, false); });
    button.addEventListener("keydown", function (event) {
      var step = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
      if (!step) return;
      event.preventDefault();
      select((i + step + buttons.length) % buttons.length, true);
    });
  });
  if (buttons.length) {
    select(0, false);
    // The first video after the rest of the page.
    var start = function () { loaded = true; select(buttons.findIndex(function (b) { return b.getAttribute("aria-selected") === "true"; }), false); };
    if (document.readyState === "complete") start(); else window.addEventListener("load", start);
  }

  // A band with an animation plays it once the band comes into view; until then,
  // and where the browser cannot tell, it shows its cover.
  if (!still && "IntersectionObserver" in window) {
    var seen = new IntersectionObserver(function (entries) {
      entries.forEach(function (entry) {
        if (!entry.isIntersecting) return;
        entry.target.querySelector("img").setAttribute("src", entry.target.dataset.gif);
        seen.unobserve(entry.target);
      });
    }, { rootMargin: "200px" });
    document.querySelectorAll(".band-shot[data-gif]").forEach(function (a) { seen.observe(a); });
  }

  // A click on a screen or a video enlarges it in the page; Esc, Close or a click
  // anywhere closes it. A click with a modifier, or a browser without <dialog>,
  // opens the file itself, as the link says.
  var zoom = document.querySelector("dialog.zoom");
  if (zoom && typeof zoom.showModal === "function") {
    var big = zoom.querySelector("img");
    document.querySelectorAll("a.tab, a.band-shot").forEach(function (a) {
      a.addEventListener("click", function (event) {
        if (event.button !== 0 || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
        event.preventDefault();
        big.setAttribute("src", a.getAttribute("href"));
        big.setAttribute("alt", a.querySelector("img").getAttribute("alt"));
        zoom.showModal();
      });
    });
    zoom.addEventListener("click", function () { zoom.close(); });
    // Closed, it stops the animation and lets it go. The event comes later than the
    // close itself: if the dialog was opened again meanwhile, keep the new image.
    zoom.addEventListener("close", function () { if (!zoom.open) big.removeAttribute("src"); });
  }

  // Copy: only where the browser lets a page write to the clipboard.
  var copy = document.querySelector("button.copy");
  if (copy && navigator.clipboard) {
    var label = copy.textContent;
    copy.hidden = false;
    copy.addEventListener("click", function () {
      navigator.clipboard.writeText(copy.dataset.copy).then(function () {
        copy.textContent = copy.dataset.copied;
        setTimeout(function () { copy.textContent = label; }, 2000);
      });
    });
  }
})();
