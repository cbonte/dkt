// The components of the widgets, built from the blocks that a `widget` annotation wraps.
// Without this script the blocks stay as they are written and the page reads the same.
(function () {
  "use strict";
  // The words of the interface in the language of the page.
  // A site writes their table in the head of the page, and an embed build in each fragment.
  // The table of the last fragment mounted wins, and the one of the page stands until then.
  var words = {};
  function readWords(node) {
    try {
      words = JSON.parse(node.textContent) || {};
    } catch (e) {
      words = {};
    }
  }
  var pageWords = document.getElementById("dkt-strings");
  if (pageWords) readWords(pageWords);
  function tr(s) {
    return words[s] || s;
  }

  var script = document.currentScript && document.currentScript.src;
  // The path of the folder of the scripts, which is the path of `base_url` in an embed build.
  var basePath = script ? new URL(script, location.href).pathname.replace(/\/[^\/]*$/, "") : "";

  // The address of the page that holds `node`: the page of its fragment, else the page of the browser.
  function pageOf(node) {
    var fragment = node && node.closest && node.closest("[data-dkt-page]");
    return fragment ? basePath + fragment.getAttribute("data-dkt-page") : location.pathname;
  }

  // The state of a widget is kept by the address of its page and its id.
  function load(id, node) {
    try {
      return JSON.parse(localStorage.getItem("dkt:" + pageOf(node) + ":" + id));
    } catch (e) {
      return null;
    }
  }

  function save(id, value, node) {
    try {
      localStorage.setItem("dkt:" + pageOf(node) + ":" + id, JSON.stringify(value));
    } catch (e) {}
  }

  function make(tag, className, text) {
    var node = document.createElement(tag);
    if (className) node.className = className;
    if (text) node.textContent = text;
    return node;
  }

  function button(text, onclick) {
    var node = make("button", "dkt-button", text);
    node.type = "button";
    node.addEventListener("click", onclick);
    return node;
  }

  function progress() {
    var line = make("p", "dkt-progress");
    var bar = make("progress");
    var label = make("span");
    label.setAttribute("role", "status");
    line.appendChild(bar);
    line.appendChild(label);
    return {
      node: line,
      set: function (done, total) {
        bar.max = total;
        bar.value = done;
        label.textContent = done + "/" + total;
      },
    };
  }

  // The button that copies a code block.
  function copyButtons(root) {
    var blocks = (root || document).querySelectorAll("pre");
    Array.prototype.forEach.call(blocks, function (pre) {
      var code = pre.querySelector("code");
      if (!code || pre.querySelector(".dkt-copy") || pre.classList.contains("dkt-screen")) return;
      var copy = make("button", "dkt-copy", tr("Copy"));
      copy.type = "button";
      copy.setAttribute("aria-label", tr("Copy the code"));
      copy.addEventListener("click", function () {
        var text = code.textContent;
        var done = function () {
          copy.textContent = tr("Copied");
          copy.setAttribute("data-done", "");
          setTimeout(function () {
            copy.textContent = tr("Copy");
            copy.removeAttribute("data-done");
          }, 1500);
        };
        if (navigator.clipboard && navigator.clipboard.writeText) {
          navigator.clipboard.writeText(text).then(done, function () {});
        } else {
          var area = make("textarea");
          area.value = text;
          document.body.appendChild(area);
          area.select();
          try {
            document.execCommand("copy");
            done();
          } catch (e) {}
          document.body.removeChild(area);
        }
      });
      pre.classList.add("dkt-copyable");
      pre.appendChild(copy);
    });
  }

  // The tabs of a group, which all show the label that the reader chose in one of them.
  var groups = {};

  function readGroup(name) {
    try {
      return localStorage.getItem("dkt-group:" + name);
    } catch (e) {
      return null;
    }
  }

  function joinGroup(name, labels, select) {
    (groups[name] = groups[name] || []).push({ labels: labels, select: select });
  }

  function chooseInGroup(name, label, source) {
    try {
      localStorage.setItem("dkt-group:" + name, label);
    } catch (e) {}
    (groups[name] || []).forEach(function (member) {
      var at = member.labels.indexOf(label);
      if (member.select !== source && at >= 0) member.select(at, false, true);
    });
  }

  // One tab for each heading of the shallowest level, with the blocks that follow it.
  // `onselect` is told the position of each tab that is chosen.
  function tabs(root, id, onselect) {
    var children = Array.prototype.slice.call(root.children);
    var level = 7;
    children.forEach(function (node) {
      var m = /^H([1-6])$/.exec(node.tagName);
      if (m) level = Math.min(level, +m[1]);
    });
    if (level === 7) return false;
    var groups = [];
    var first = null;
    children.forEach(function (node) {
      if (node.tagName === "H" + level) {
        groups.push({ heading: node, blocks: [] });
        if (!first) first = node;
      } else if (groups.length) {
        groups[groups.length - 1].blocks.push(node);
      }
    });
    var list = make("div", "dkt-tablist");
    list.setAttribute("role", "tablist");
    root.insertBefore(list, first);
    var tabsList = [];
    var panels = groups.map(function (group, i) {
      var panel = make("div", "dkt-panel");
      var named = (group.heading.querySelector("a") || group.heading).textContent.trim();
      if (named === root.getAttribute("data-frame")) panel.classList.add("dkt-framed");
      panel.id = "dkt-" + id + "-panel-" + i;
      panel.setAttribute("role", "tabpanel");
      panel.setAttribute("aria-labelledby", "dkt-" + id + "-tab-" + i);
      root.insertBefore(panel, group.heading);
      group.heading.classList.add("dkt-sr");
      panel.appendChild(group.heading);
      group.blocks.forEach(function (node) {
        panel.appendChild(node);
      });
      var link = group.heading.querySelector("a");
      var tab = make("button", "dkt-tab", (link || group.heading).textContent.trim());
      tab.type = "button";
      tab.id = "dkt-" + id + "-tab-" + i;
      tab.setAttribute("role", "tab");
      tab.setAttribute("aria-controls", panel.id);
      tab.addEventListener("click", function () {
        select(i, false);
      });
      tab.addEventListener("keydown", function (event) {
        var to = { ArrowRight: i + 1, ArrowLeft: i - 1, Home: 0, End: panels.length - 1 }[event.key];
        if (to === undefined) return;
        event.preventDefault();
        select((to + panels.length) % panels.length, true);
      });
      list.appendChild(tab);
      tabsList.push(tab);
      return panel;
    });
    var group = root.getAttribute("data-group");
    var labels = tabsList.map(function (tab) {
      return tab.textContent;
    });
    // `quiet` is a choice that another group of the same name made, which is not told again.
    function select(index, focus, quiet) {
      panels.forEach(function (panel, i) {
        var on = i === index;
        panel.hidden = !on;
        tabsList[i].setAttribute("aria-selected", on ? "true" : "false");
        tabsList[i].tabIndex = on ? 0 : -1;
      });
      if (focus) tabsList[index].focus();
      save(id, index, root);
      if (onselect) onselect(index);
      if (group && !quiet) chooseInGroup(group, labels[index], select);
    }
    var start = load(id, root);
    var chosen = group ? labels.indexOf(readGroup(group)) : -1;
    if (chosen >= 0) start = chosen;
    var target = location.hash && document.getElementById(decodeURIComponent(location.hash.slice(1)));
    panels.forEach(function (panel, i) {
      if (target && panel.contains(target)) start = i;
    });
    if (group) joinGroup(group, labels, select);
    select(typeof start === "number" && start < panels.length ? start : 0, false, true);
    return true;
  }

  // The boxes of a list of tasks, which the page lets the reader tick.
  function checklist(root, id) {
    var boxes = Array.prototype.slice.call(root.querySelectorAll('input[type="checkbox"]'));
    if (!boxes.length) return false;
    var bar = progress();
    root.insertBefore(bar.node, root.firstChild);
    var saved = load(id, root) || [];
    function update() {
      var done = boxes.filter(function (box) {
        return box.checked;
      });
      bar.set(done.length, boxes.length);
      save(
        id,
        boxes.map(function (box) {
          return box.checked;
        }),
        root
      );
    }
    boxes.forEach(function (box, i) {
      box.disabled = false;
      if (saved[i] !== undefined) box.checked = !!saved[i];
      box.addEventListener("change", update);
    });
    update();
    return true;
  }

  // The items of an ordered list, done one after the other.
  function steps(root, id) {
    var list = root.querySelector("ol");
    if (!list) return false;
    var items = Array.prototype.slice.call(list.children).filter(function (node) {
      return node.tagName === "LI";
    });
    var bar = progress();
    root.insertBefore(bar.node, list);
    var done = load(id, root) || [];
    var buttons = items.map(function (item, i) {
      var toggle = button("", function () {
        done[i] = !done[i];
        update();
        if (done[i] && buttons[i + 1]) {
          items[i + 1].scrollIntoView({ block: "nearest" });
          buttons[i + 1].focus();
        }
      });
      item.appendChild(toggle);
      return toggle;
    });
    function update() {
      var current = -1;
      var count = 0;
      items.forEach(function (item, i) {
        item.classList.toggle("dkt-done", !!done[i]);
        if (done[i]) count++;
        else if (current < 0) current = i;
      });
      items.forEach(function (item, i) {
        item.classList.toggle("dkt-current", i === current);
        buttons[i].textContent = done[i] ? tr("Undo") : tr("Mark as done");
      });
      bar.set(count, items.length);
      save(id, done, root);
    }
    update();
    return true;
  }

  // The items of a list are the choices. What follows the list shows once one is chosen.
  function quiz(root, id) {
    var list = root.querySelector("ul, ol");
    var answer = parseInt(root.getAttribute("data-answer"), 10) - 1;
    if (!list || !(answer >= 0)) return false;
    var choices = Array.prototype.slice.call(list.children).filter(function (node) {
      return node.tagName === "LI";
    });
    if (answer >= choices.length) return false;
    var after = [];
    var block = list;
    while (block.parentNode !== root) block = block.parentNode;
    for (var next = block.nextElementSibling; next; next = next.nextElementSibling) {
      next.classList.add("dkt-after");
      after.push(next);
    }
    var result = make("p", "dkt-result");
    result.setAttribute("role", "status");
    var again = button(tr("Try again"), function () {
      show(null);
      save(id, null, root);
    });
    block.parentNode.insertBefore(result, block.nextSibling);
    block.parentNode.insertBefore(again, result.nextSibling);
    list.setAttribute("role", "radiogroup");
    function show(chosen) {
      choices.forEach(function (choice, i) {
        choice.classList.toggle("dkt-right", chosen !== null && i === answer);
        choice.classList.toggle("dkt-wrong", chosen === i && i !== answer);
        choice.setAttribute("aria-checked", chosen === i ? "true" : "false");
        choice.setAttribute("aria-disabled", chosen === null ? "false" : "true");
      });
      result.textContent = chosen === null ? "" : chosen === answer ? tr("Correct.") : tr("Not quite.");
      again.hidden = chosen === null;
      after.forEach(function (node) {
        node.hidden = chosen === null;
      });
    }
    choices.forEach(function (choice, i) {
      choice.setAttribute("role", "radio");
      choice.tabIndex = 0;
      function pick() {
        if (choice.getAttribute("aria-disabled") === "true") return;
        show(i);
        save(id, i, root);
      }
      choice.addEventListener("click", pick);
      choice.addEventListener("keydown", function (event) {
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          pick();
        }
      });
    });
    var chosen = load(id, root);
    show(typeof chosen === "number" && chosen < choices.length ? chosen : null);
    return true;
  }

  var icons = {
    previous: '<path d="M15 5l-7 7 7 7"/>',
    next: '<path d="M9 5l7 7-7 7"/>',
    pause: '<path d="M8 5v14M16 5v14"/>',
    play: '<path d="M8 5l11 7-11 7z" fill="currentColor"/>',
    restart: '<path d="M2 4v6h6"/><path d="M4.5 15a9 9 0 1 0 2.1-9.4L2 10"/>',
  };

  function icon(name) {
    return (
      '<svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true" focusable="false" fill="none" ' +
      'stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">' +
      icons[name] +
      "</svg>"
    );
  }

  function iconButton(name, label, onclick) {
    var node = make("button", "dkt-icon");
    node.type = "button";
    node.setAttribute("aria-label", label);
    node.innerHTML = icon(name);
    node.addEventListener("click", onclick);
    return node;
  }

  // The dialog that shows a picture larger, made once in the element `.dkt` that holds the picture.
  function showLarger(image) {
    var holder = image.closest(".dkt") || document.body;
    var lightbox = holder.querySelector(":scope > dialog.dkt-lightbox");
    if (!lightbox) {
      lightbox = make("dialog", "dkt-lightbox");
      lightbox.setAttribute("aria-label", tr("Enlarged picture"));
      lightbox.appendChild(make("img"));
      lightbox.addEventListener("click", function () {
        lightbox.close();
      });
      holder.appendChild(lightbox);
    }
    var big = lightbox.querySelector("img");
    big.src = image.currentSrc || image.src;
    big.alt = image.alt;
    lightbox.showModal();
  }

  // The slides as a list of tabs, and the picture of the chosen one in a window beside it. It moves on
  // by itself while the bar of the active tab fills, holds while the pointer or the focus is on it,
  // and stops once the reader chooses a tab. A click on a picture shows it larger.
  function tabbed(root, track, slides, delay, reduced) {
    var count = slides.length;
    var current = 0;
    var stopped = reduced || !delay;
    var list = make("div", "dkt-tabs");
    list.setAttribute("role", "tablist");
    list.setAttribute("aria-orientation", "vertical");
    var tabs = slides.map(function (slide, i) {
      var figure = slide.querySelector("figure");
      var image = slide.querySelector("img");
      var caption = slide.querySelector("figcaption");
      var tab = make("button", "dkt-tab");
      tab.type = "button";
      tab.setAttribute("role", "tab");
      tab.appendChild(make("span", "dkt-n", (i < 9 ? "0" : "") + (i + 1)));
      tab.appendChild(make("span", "dkt-t", (figure && figure.getAttribute("data-title")) || (image && image.alt) || ""));
      if (caption) tab.appendChild(make("span", "dkt-d", caption.textContent));
      tab.appendChild(make("span", "dkt-progress"));
      slide.setAttribute("role", "tabpanel");
      list.appendChild(tab);
      return tab;
    });
    var toggle = null;
    if (delay) {
      toggle = make("button", "dkt-icon dkt-toggle");
      toggle.type = "button";
      toggle.innerHTML = icon("pause") + icon("play");
      list.appendChild(toggle);
    }
    var chrome = make("div", "dkt-chrome");
    for (var k = 0; k < 3; k++) chrome.appendChild(make("i"));
    var label = make("span", "dkt-label");
    chrome.appendChild(label);
    var frame = make("div", "dkt-window");
    root.insertBefore(frame, track);
    frame.appendChild(chrome);
    frame.appendChild(track);
    root.insertBefore(list, frame);
    if (delay) root.style.setProperty("--dkt-delay", delay + "ms");

    function restart() {
      root.classList.remove("dkt-play");
      void root.offsetWidth;
      if (!stopped) root.classList.add("dkt-play");
    }
    function show(to, focus) {
      current = (to + count) % count;
      tabs.forEach(function (tab, i) {
        var on = i === current;
        tab.setAttribute("aria-selected", String(on));
        tab.tabIndex = on ? 0 : -1;
        slides[i].setAttribute("data-active", String(on));
      });
      label.textContent = tabs[current].querySelector(".dkt-t").textContent;
      restart();
      if (focus) tabs[current].focus();
    }
    function words(playing) {
      if (!toggle) return;
      toggle.setAttribute("aria-label", playing ? tr("Pause the automatic scroll") : tr("Play the automatic scroll"));
      toggle.setAttribute("data-state", playing ? "playing" : "paused");
    }
    function halt() {
      stopped = true;
      root.classList.remove("dkt-play");
      words(false);
    }

    tabs.forEach(function (tab, i) {
      tab.addEventListener("click", function () {
        halt();
        show(i);
      });
      tab.addEventListener("keydown", function (event) {
        var to = { ArrowDown: current + 1, ArrowRight: current + 1, ArrowUp: current - 1, ArrowLeft: current - 1, Home: 0, End: count - 1 }[event.key];
        if (to === undefined) return;
        event.preventDefault();
        halt();
        show(to, true);
      });
    });
    if (toggle) {
      toggle.addEventListener("click", function () {
        if (stopped) {
          stopped = false;
          words(true);
          restart();
        } else {
          halt();
        }
      });
    }
    root.addEventListener("animationend", function (event) {
      if (event.animationName === "dkt-fill") show(current + 1);
    });
    root.addEventListener("mouseenter", function () {
      root.classList.add("dkt-held");
    });
    root.addEventListener("mouseleave", function () {
      root.classList.remove("dkt-held");
    });
    root.addEventListener("focusin", function () {
      root.classList.add("dkt-held");
    });
    root.addEventListener("focusout", function () {
      root.classList.remove("dkt-held");
    });
    var from = null;
    track.addEventListener("pointerdown", function (event) {
      from = event.clientX;
    });
    track.addEventListener("pointerup", function (event) {
      if (from === null) return;
      var moved = event.clientX - from;
      from = null;
      if (Math.abs(moved) > 50) {
        halt();
        show(current + (moved < 0 ? 1 : -1));
      }
    });
    track.addEventListener("click", function (event) {
      var zoom = event.target.closest(".dkt-zoom");
      if (!zoom) return;
      halt();
      showLarger(zoom.querySelector("img"));
    });

    root.classList.add("dkt-ready");
    words(!stopped);
    show(0);
    return true;
  }

  // The slides are a row that the page scrolls. The script adds the buttons, the dots, the loop,
  // the automatic scroll and the larger view, which the annotation asks for.
  function carousel(root, id) {
    var track = root.querySelector(".dkt-track");
    if (!track) return false;
    var slides = Array.prototype.slice.call(track.children).filter(function (slide) {
      var empty = !slide.children.length && !slide.textContent.trim();
      if (empty) track.removeChild(slide);
      return !empty;
    });
    var count = slides.length;
    if (count < 2) return false;
    var looping = root.hasAttribute("data-loop");
    var delay = parseInt(root.getAttribute("data-autoplay"), 10) || 0;
    var most = Math.max.apply(null, (root.getAttribute("data-show") || "1").split(" ").map(Number));
    var reduced = window.matchMedia && matchMedia("(prefers-reduced-motion: reduce)").matches;
    var pad = looping ? Math.min(Math.max(3, most), count) : 0;
    var timer = null;
    var held = false;
    var stopped = reduced;
    var settling = null;

    slides.forEach(function (slide, i) {
      slide.setAttribute("role", "group");
      slide.setAttribute("aria-roledescription", "slide");
      slide.setAttribute("aria-label", i + 1 + " of " + count);
    });
    root.setAttribute("role", "region");
    root.setAttribute("aria-roledescription", "carousel");

    if (root.hasAttribute("data-zoom")) {
      Array.prototype.forEach.call(track.querySelectorAll("picture, img"), function (node) {
        if (node.tagName === "IMG" && node.parentNode.tagName === "PICTURE") return;
        var image = node.tagName === "IMG" ? node : node.querySelector("img");
        var zoom = make("button", "dkt-zoom");
        zoom.type = "button";
        zoom.setAttribute("aria-label", tr("Enlarge: ") + (image.alt || "picture"));
        node.parentNode.insertBefore(zoom, node);
        zoom.appendChild(node);
      });
    }

    if (root.getAttribute("data-layout") === "tabs") return tabbed(root, track, slides, delay, reduced);

    // The row is the slides, with the last ones in front and the first ones behind, so it never ends.
    function copy(slide) {
      var clone = slide.cloneNode(true);
      clone.setAttribute("aria-hidden", "true");
      Array.prototype.forEach.call(clone.querySelectorAll("button, a"), function (node) {
        node.tabIndex = -1;
      });
      return clone;
    }
    for (var k = 0; k < pad; k++) {
      track.insertBefore(copy(slides[count - 1 - k]), track.firstChild);
      track.appendChild(copy(slides[k]));
    }

    function step() {
      return slides[0].offsetWidth + (parseFloat(getComputedStyle(track).columnGap) || 0);
    }
    function position() {
      return Math.round(track.scrollLeft / step());
    }
    function visible() {
      return Math.max(1, Math.round(track.clientWidth / step()));
    }
    function last() {
      return looping ? count + 2 * pad - 1 : Math.max(0, count - visible());
    }
    function current() {
      return looping ? (((position() - pad) % count) + count) % count : Math.min(position(), count - 1);
    }
    function jump(to) {
      track.style.scrollSnapType = "none";
      track.scrollLeft = to * step();
      requestAnimationFrame(function () {
        requestAnimationFrame(function () {
          track.style.scrollSnapType = "";
        });
      });
    }
    function go(to) {
      track.scrollTo({
        left: Math.max(0, Math.min(last(), to)) * step(),
        behavior: reduced ? "auto" : "smooth",
      });
    }
    function settle() {
      if (looping) {
        var at = position();
        if (at < pad) jump(at + count);
        else if (at >= pad + count) jump(at - count);
      }
      mark();
    }

    var controls = make("div", "dkt-controls");
    var previous = iconButton("previous", tr("Previous slides"), function () {
      halt();
      go(position() - 1);
    });
    var following = iconButton("next", tr("Next slides"), function () {
      halt();
      go(position() + 1);
    });
    var dots = make("span", "dkt-dots");
    var marks = slides.map(function (slide, i) {
      var dot = make("button", "dkt-dot");
      dot.type = "button";
      dot.setAttribute("aria-label", tr("Show slides from ") + (i + 1));
      dot.addEventListener("click", function () {
        halt();
        go(pad + i);
      });
      dots.appendChild(dot);
      return dot;
    });
    var toggle = null;
    controls.appendChild(previous);
    controls.appendChild(dots);
    controls.appendChild(following);
    if (delay) {
      toggle = make("button", "dkt-icon dkt-toggle");
      toggle.type = "button";
      toggle.innerHTML = icon("pause") + icon("play");
      toggle.addEventListener("click", function () {
        if (stopped) {
          stopped = false;
          play();
        } else {
          halt();
        }
      });
      controls.appendChild(toggle);
    }
    root.appendChild(controls);

    function mark() {
      var at = current();
      marks.forEach(function (dot, i) {
        dot.setAttribute("aria-current", i === at ? "true" : "false");
      });
      previous.disabled = !looping && position() <= 0;
      following.disabled = !looping && position() >= last();
    }
    function label(playing) {
      if (!toggle) return;
      toggle.setAttribute("aria-label", playing ? tr("Pause the automatic scroll") : tr("Play the automatic scroll"));
      toggle.setAttribute("data-state", playing ? "playing" : "paused");
    }
    function tick() {
      if (held || document.hidden) return;
      go(!looping && position() >= last() ? 0 : position() + 1);
    }
    function play() {
      if (!delay || timer || stopped) return;
      timer = setInterval(tick, delay);
      label(true);
    }
    function halt() {
      stopped = true;
      clearInterval(timer);
      timer = null;
      label(false);
    }

    track.addEventListener(
      "scroll",
      function () {
        mark();
        clearTimeout(settling);
        settling = setTimeout(settle, 140);
      },
      { passive: true }
    );
    track.addEventListener("keydown", function (event) {
      if (event.key !== "ArrowRight" && event.key !== "ArrowLeft") return;
      halt();
      go(position() + (event.key === "ArrowRight" ? 1 : -1));
      event.preventDefault();
    });
    track.addEventListener("pointerdown", halt);
    root.addEventListener("mouseenter", function () {
      held = true;
    });
    root.addEventListener("mouseleave", function () {
      held = false;
    });
    root.addEventListener("focusin", function () {
      held = true;
    });
    root.addEventListener("focusout", function () {
      held = false;
    });
    track.addEventListener("click", function (event) {
      var zoom = event.target.closest(".dkt-zoom");
      if (!zoom) return;
      halt();
      showLarger(zoom.querySelector("img"));
    });
    var life = lifeOf(root);
    window.addEventListener(
      "resize",
      function () {
        jump(pad + current());
        mark();
      },
      { signal: life.signal }
    );
    life.stop(function () {
      clearInterval(timer);
      clearTimeout(settling);
    });

    root.classList.add("dkt-ready");
    jump(pad);
    mark();
    label(!stopped);
    play();
    return true;
  }

  var builders = { tabs: tabs, checklist: checklist, steps: steps, quiz: quiz, carousel: carousel };

  // The elements that are mounted, each with what `unmount` stops.
  var mounted = new Map();
  // What other scripts start on each element that is mounted, in the order they were added.
  var uses = [];

  // What a mount holds: `signal` ends its listeners, and `stop` adds what `unmount` runs.
  function makeLife() {
    var controller = typeof AbortController === "function" ? new AbortController() : null;
    var stops = [];
    return {
      signal: controller ? controller.signal : undefined,
      stop: function (fn) {
        stops.push(fn);
      },
      end: function () {
        stops.splice(0).reverse().forEach(function (fn) {
          try {
            fn();
          } catch (e) {
            if (window.console) console.error(e);
          }
        });
        if (controller) controller.abort();
      },
    };
  }

  // The life of the mounted element that holds `node`.
  // A node outside every mounted element gets a life that never ends.
  var forever = makeLife();
  function lifeOf(node) {
    var found = forever;
    mounted.forEach(function (life, root) {
      if (root.contains(node)) found = life;
    });
    return found;
  }

  function build(root) {
    var build = builders[root.getAttribute("data-widget")];
    try {
      if (build && build(root, root.getAttribute("data-id"))) root.classList.add("dkt-ready");
    } catch (e) {
      if (window.console) console.error(e);
    }
  }

  // A name that is defined in several places is written `<span data-choice>` around a link and the
  // links of the places. The first link becomes a button that opens the others as a menu.
  function choices(root, life) {
    var open = null;
    function close() {
      if (!open) return;
      open.menu.hidden = true;
      open.toggle.setAttribute("aria-expanded", "false");
      open = null;
    }
    var nodes = root.querySelectorAll("span[data-choice]");
    if (!nodes.length) return;
    document.addEventListener(
      "click",
      function (event) {
        if (open && !open.node.contains(event.target)) close();
      },
      { signal: life.signal }
    );
    document.addEventListener(
      "keydown",
      function (event) {
        if (event.key === "Escape") close();
      },
      { signal: life.signal }
    );
    Array.prototype.forEach.call(nodes, function (node) {
      var links = node.querySelectorAll("a");
      if (links.length < 3) return;
      var toggle = make("button", "dkt-choice-toggle");
      toggle.type = "button";
      toggle.setAttribute("aria-expanded", "false");
      toggle.setAttribute("aria-haspopup", "true");
      toggle.innerHTML = links[0].innerHTML;
      var menu = make("ul", "dkt-choice-menu");
      menu.hidden = true;
      menu.appendChild(make("li", "dkt-choice-header", tr("Defined in sections:")));
      Array.prototype.slice.call(links, 1).forEach(function (link) {
        var item = make("li");
        item.appendChild(link);
        menu.appendChild(item);
      });
      node.textContent = "";
      node.appendChild(toggle);
      node.appendChild(menu);
      node.classList.add("dkt-choice-ready");
      toggle.addEventListener("click", function () {
        var wasOpen = open && open.node === node;
        close();
        if (wasOpen) return;
        menu.hidden = false;
        toggle.setAttribute("aria-expanded", "true");
        open = { node: node, menu: menu, toggle: toggle };
      });
    });
  }

  // Each file is loaded once for the page, and a file that the page already loads is not loaded again.
  var loading = {};
  function loadFile(name) {
    if (!loading[name]) {
      var dir = script.replace(/[^\/]*$/, "");
      var css = /\.css$/.test(name);
      var there = document.querySelector(css ? 'link[rel="stylesheet"][href$="/' + name + '"]' : 'script[src$="/' + name + '"]');
      loading[name] = there && !css ? Promise.resolve() : new Promise(function (done) {
        if (there) return done();
        var node = document.createElement(css ? "link" : "script");
        if (css) {
          node.rel = "stylesheet";
          node.href = dir + name;
          done();
        } else {
          node.src = dir + name;
          node.onload = done;
          node.onerror = done;
        }
        document.head.appendChild(node);
      });
    }
    return loading[name];
  }

  // Loads styles, then scripts one after the other, and calls `then` when they are all there.
  function loadAssets(sheets, scripts, then) {
    sheets.forEach(loadFile);
    scripts.reduce(function (before, file) {
      return before.then(function () {
        return loadFile(file);
      });
    }, Promise.resolve()).then(then);
  }

  // The animated scenes: their style, then their scripts in the order they need one another.
  // `scenes.js` starts the scenes of every mounted element once it is there.
  function loadScenes() {
    loadAssets(["scenes.css", "sound.css"], ["sound.js", "scenes-run.js", "scenes-kit.js", "scenes.js"]);
  }

  // A page with slides gets a button that shows one slide at a time on the whole screen.
  //
  // The sequence is the machine of `slides-core.js`.
  // Every key, click, end of a voice and timer becomes an event, the machine gives the next state and its effects,
  // and the page runs the effects, then draws the state.
  function slides(within, life) {
    var root = within.querySelector(".dkt-slides");
    if (!root) return;
    var list = Array.prototype.slice.call(root.querySelectorAll(":scope > .slide"));
    // The volume of the music under the voice, from 0 to 1.
    var MUSIC_LEVEL = 0.25;
    // The space between the caption and the bar, in pixels.
    var CAPTION_GAP = 8;
    var bar = make("div", "dkt-slides-bar");
    var count = make("span", "dkt-slides-count");
    count.setAttribute("aria-live", "polite");
    // The way in: a button with a play mark, and what the presentation holds.
    var open = button("", function () {
      dispatch({ type: "ENTER", slide: 0 });
    });
    open.className += " dkt-slides-open";
    var entry = make("div", "dkt-slides-entry");

    // The sound of the slides: a cue at each change, the voices of a slide, and the music of the presentation.
    var files = {};
    var music = root.getAttribute("data-music");
    if (music) files.music = music;
    // What a slide says, in order: its own narration, then each one that frames parts of the slide.
    var voices = list.map(function (slide, at) {
      var out = [];
      var own = slide.getAttribute("data-narration");
      if (own) {
        files["slide-" + at] = own;
        out.push({ name: "slide-" + at, part: "", text: slide.getAttribute("data-caption") || "" });
      }
      Array.prototype.forEach.call(slide.querySelectorAll(".slide-voice"), function (node) {
        var k = node.getAttribute("data-voice");
        var name = "slide-" + at + "-" + k;
        files[name] = node.getAttribute("data-file");
        out.push({ name: name, part: k, text: node.getAttribute("data-caption") || "" });
      });
      return out;
    });
    // What the machine knows of the slides: the parts that the narrations frame and the length of their captions.
    var deck = {
      slides: voices.map(function (told) {
        return {
          voices: told.map(function (v) {
            return { part: v.part, chars: v.text.length };
          }),
        };
      }),
    };
    var narrated = voices.some(function (told) {
      return told.length > 0;
    });
    var captioned = voices.some(function (told) {
      return told.some(function (v) {
        return v.text;
      });
    });
    var reduced = function () {
      return !!(window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches);
    };
    // Scrolls the body of the slide, and nothing else, so that the part shows in the middle.
    function bringIntoView(node) {
      var body = node.closest(".slide-body");
      if (!body || body.scrollHeight <= body.clientHeight) return;
      var at = node.getBoundingClientRect(), box = body.getBoundingClientRect();
      if (at.top >= box.top && at.bottom <= box.bottom) return;
      body.scrollTo({ top: body.scrollTop + (at.top - box.top) - (box.height - at.height) / 2, behavior: reduced() ? "auto" : "smooth" });
    }
    // Frames the parts that the narration `k` speaks of, and softens the other parts that a narration frames.
    function frameParts(at, k) {
      Array.prototype.forEach.call(list[at].querySelectorAll("[data-say]"), function (node) {
        var mine = !!k && (" " + node.getAttribute("data-say") + " ").indexOf(" " + k + " ") >= 0;
        node.classList.toggle("dkt-say-on", mine);
        node.classList.toggle("dkt-say-off", !!k && !mine);
        if (mine) bringIntoView(node);
      });
    }
    // The parts that a narration frames show once it reaches them, when the page asks for it.
    var reveals = root.hasAttribute("data-reveal");
    function reveal(at, n) {
      if (!reveals) return;
      Array.prototype.forEach.call(list[at].querySelectorAll("[data-say]:not(mark)"), function (node) {
        var part = Math.min.apply(null, node.getAttribute("data-say").split(" ").map(Number));
        node.classList.toggle("dkt-said", part <= n);
      });
    }
    // The text of the narration, under the slide.
    var caption = make("div", "dkt-slides-caption");
    caption.setAttribute("aria-live", "off");
    function say(text) {
      caption.textContent = text || "";
      caption.classList.toggle("dkt-caption-on", !!text);
    }
    // The progress of the presentation: a cell for each slide, filled by the narrations that were told.
    var progress = make("div", "dkt-slides-progress");
    progress.setAttribute("role", "progressbar");
    progress.setAttribute("aria-label", tr("Progress of the presentation"));
    progress.setAttribute("aria-valuemin", "1");
    progress.setAttribute("aria-valuemax", String(list.length));
    var titles = list.map(function (slide, at) {
      var heading = slide.querySelector("h1, h2");
      return heading ? heading.textContent.replace(/\s+/g, " ").trim() : tr("Slide ") + (at + 1);
    });
    var cells = list.map(function (slide, at) {
      var cell = make("button", "dkt-prog-cell");
      cell.type = "button";
      cell.title = titles[at];
      cell.style.flexGrow = String(Math.max(1, voices[at].length));
      var fill = make("span", "dkt-prog-fill");
      cell.appendChild(fill);
      cell.addEventListener("click", function () {
        dispatch({ type: "GOTO", slide: at });
      });
      progress.appendChild(cell);
      return fill;
    });

    // The machine, loaded with the scripts of the presentation.
    var Core = null;
    var state = null;
    // The slide asked before the machine was there.
    var pending = null;
    var sound = null;
    var soundButton = null;
    var voiceButton = null;
    // The only voice and the only timer of the presentation.
    var voice = null;
    var timer = 0;
    var queue = [];
    var busy = false;
    // Runs an event through the machine, then its effects, then draws the state.
    // An event that an effect raises waits for the end of the one that runs.
    function dispatch(event) {
      if (!Core) {
        if (event.type === "ENTER") pending = event.slide;
        return;
      }
      queue.push(event);
      if (busy) return;
      busy = true;
      try {
        while (queue.length) {
          var item = queue.shift();
          item.now = Date.now();
          item.env = { sound: !!(sound && sound.enabled), voice: !sound || sound.channelOn("voice") };
          var before = state;
          var out = Core.reduce(state, item, deck);
          state = out.state;
          out.effects.forEach(run);
          render(before, item);
        }
      } finally {
        busy = false;
      }
    }
    function run(effect) {
      switch (effect.type) {
        case "cut":
          clearTimeout(timer);
          timer = 0;
          if (voice) voice.stop();
          voice = null;
          break;
        case "timer":
          clearTimeout(timer);
          timer = setTimeout(function () {
            timer = 0;
            dispatch({ type: "TIMER", token: effect.token });
          }, effect.ms);
          break;
        case "speak":
          speak(effect.slide, effect.step, effect.token);
          break;
        case "pause":
          if (voice) voice.pause();
          break;
        case "resume":
          if (voice) voice.resume();
          break;
        case "cue":
          if (sound) sound.event("slide");
          break;
        case "music":
          if (sound && sound.enabled && files.music) sound.loop("music", MUSIC_LEVEL);
          break;
        case "silence":
          if (sound) sound.stop();
          break;
        case "enableSound":
          if (soundButton && !(sound && sound.enabled)) soundButton.click();
          break;
        case "enableVoice":
          if (voiceButton && sound && !sound.channelOn("voice")) voiceButton.click();
          break;
        case "open":
          opened();
          break;
        case "close":
          closed();
          break;
      }
    }
    // Plays the narration `step` of the slide `at`, and asks for the one that follows.
    function speak(at, step, token) {
      var told = voices[at][step];
      var handle = sound ? sound.narrate(told.name, function (ok) {
        if (voice === handle) voice = null;
        dispatch({ type: "VOICE_DONE", token: token, ok: ok });
      }) : null;
      voice = handle;
      if (!handle) {
        dispatch({ type: "VOICE_DONE", token: token, ok: false });
        return;
      }
      handle.el.addEventListener("timeupdate", function () {
        if (voice === handle) drawProgress(false);
      });
      var after = voices[at][step + 1] || (voices[at + 1] && voices[at + 1][0]);
      if (after) sound.preload(after.name);
    }

    // What was drawn last, so that a state draws only what changed.
    var drawn = { slide: -1, frame: null, reveal: null, caption: null };
    var shown = [];
    function render(before, event) {
      var s = state;
      var v = Core.view(s, deck);
      var moved = s.slide !== drawn.slide;
      if (moved) {
        if (drawn.slide >= 0) frameParts(drawn.slide, "");
        drawn.frame = drawn.reveal = null;
        list.forEach(function (slide, at) {
          slide.classList.toggle("dkt-slide-current", at === s.slide);
        });
        count.textContent = s.slide + 1 + " / " + list.length;
        progress.setAttribute("aria-valuenow", String(s.slide + 1));
        progress.setAttribute("aria-valuetext", tr("Slide ") + (s.slide + 1) + tr(" of ") + list.length + ": " + titles[s.slide]);
        drawn.slide = s.slide;
        if (s.presenting) history.replaceState(null, "", "#slide-" + (s.slide + 1));
        announce();
      }
      if (v.frame !== drawn.frame) {
        frameParts(s.slide, v.frame);
        drawn.frame = v.frame;
      }
      if (v.reveal !== drawn.reveal) {
        reveal(s.slide, v.reveal);
        drawn.reveal = v.reveal;
      }
      var text = v.caption >= 0 ? voices[s.slide][v.caption].text : "";
      if (text !== drawn.caption) {
        say(text);
        drawn.caption = text;
      }
      if (playButton.getAttribute("aria-label") !== tr(v.label)) {
        playButton.innerHTML = icon(v.label === "Pause" ? "pause" : "play");
        playButton.setAttribute("aria-label", tr(v.label));
        playButton.title = tr(v.label);
      }
      status.hidden = !s.broken;
      var glide = { TIMER: true, VOICE_DONE: true, PLAY: true, HIDE: true, AUTO: true };
      drawProgress(moved || !before || !glide[event.type]);
    }
    // A cell is full for a slide that was passed, and fills with the narrations told in the current one.
    // While a voice speaks, the cell follows it.
    // The cells change at once on a jump or when a cell shrinks, and glide only as the voice goes forward.
    function drawProgress(still) {
      var position = voice ? voice.position : 0;
      var shares = cells.map(function (fill, at) {
        return Math.round(Core.share(state, deck, at, position) * 1000) / 10;
      });
      if (!still) {
        still = shares.some(function (share, at) {
          return share < (shown[at] || 0) - 0.05;
        });
      }
      if (still) progress.classList.add("dkt-prog-still");
      cells.forEach(function (fill, at) {
        fill.style.width = shares[at] + "%";
      });
      if (still) {
        void progress.offsetWidth;
        progress.classList.remove("dkt-prog-still");
      }
      shown = shares;
    }
    // The caption stands above the bar, whatever height the bar takes on the screen.
    function placeCaption() {
      if (!state || !state.presenting) return;
      var top = Math.min(bar.getBoundingClientRect().top, progress.getBoundingClientRect().top);
      caption.style.bottom = Math.max(0, Math.round(root.getBoundingClientRect().bottom - top + CAPTION_GAP)) + "px";
    }
    if (window.ResizeObserver) {
      var watch = new ResizeObserver(placeCaption);
      watch.observe(bar);
      watch.observe(progress);
      life.stop(function () {
        watch.disconnect();
      });
    }
    window.addEventListener("resize", placeCaption, { signal: life.signal });

    function opened() {
      root.classList.add("dkt-presenting");
      document.documentElement.classList.add("dkt-presenting");
      root.setAttribute("role", "dialog");
      root.setAttribute("aria-label", tr("Presentation: ") + titles[0]);
      root.tabIndex = -1;
      root.focus({ preventScroll: true });
      drawn.slide = -1;
      placeCaption();
      // The whole page goes full screen, and the presentation covers it.
      // The page keeps its own style in print, which a full screen element would lose.
      var page = document.documentElement;
      if (page.requestFullscreen && !document.fullscreenElement) {
        page.requestFullscreen().then(function () {
          // The presentation was left while the browser granted the full screen.
          if (!state.presenting && document.fullscreenElement && document.exitFullscreen) document.exitFullscreen().catch(function () {});
        }, function () {});
      }
    }
    function closed() {
      root.classList.remove("dkt-presenting", "dkt-notes");
      document.documentElement.classList.remove("dkt-presenting");
      notesButton.setAttribute("aria-pressed", "false");
      root.removeAttribute("role");
      root.removeAttribute("aria-label");
      root.removeAttribute("tabindex");
      if (document.fullscreenElement && document.exitFullscreen) document.exitFullscreen().catch(function () {});
      if (/^#slide-\d+$/.test(location.hash)) history.replaceState(null, "", location.pathname + location.search);
      if (!leaving) open.focus();
    }

    // The transport: back to the start of the slide, the step before, play or pause, the step after.
    var ICONS = {
      rewind: '<path d="M12 5V2L7 7l5 5V8a5 5 0 1 1-5 5H5a7 7 0 1 0 7-8z"/>',
      previous: '<path d="M6 5h2v14H6z"/><path d="M20 5v14L9 12z"/>',
      next: '<path d="M16 5h2v14h-2z"/><path d="M4 5v14l11-7z"/>',
      play: '<path d="M7 4.5v15l13-7.5z"/>',
      pause: '<path d="M6 5h4v14H6zM14 5h4v14h-4z"/>'
    };
    function icon(name) {
      return '<svg viewBox="0 0 24 24" aria-hidden="true" focusable="false">' + ICONS[name] + "</svg>";
    }
    function control(name, label, type) {
      var node = button("", function () {
        dispatch({ type: type });
      });
      node.className = "dkt-button dkt-ctl dkt-ctl-" + name;
      node.innerHTML = icon(name);
      node.setAttribute("aria-label", label);
      node.title = label;
      return node;
    }
    // A button that holds a state, shown by its mark and by `aria-pressed`.
    function toggle(text, name, title, on, change) {
      var node = button(text, function () {
        on = node.getAttribute("aria-pressed") !== "true";
        node.setAttribute("aria-pressed", String(on));
        change(on);
      });
      node.className += " dkt-slides-toggle dkt-slides-toggle-" + name;
      node.title = title;
      node.setAttribute("aria-pressed", String(on));
      return node;
    }
    function toggleNotes(on) {
      root.classList.toggle("dkt-notes", on);
      notesButton.setAttribute("aria-pressed", String(root.classList.contains("dkt-notes")));
    }
    var rewind = control("rewind", tr("Back to the start of the slide"), "RESTART");
    var previous = control("previous", tr("Previous step"), "PREV");
    var playButton = control("play", tr("Play"), "PLAY");
    var next = control("next", tr("Next step"), "NEXT");
    // The voice that failed again and again is given up, and the bar says so.
    var status = make("span", "dkt-slides-status", tr("Voice unavailable"));
    status.setAttribute("role", "status");
    status.hidden = true;
    // The next slide follows the last narration of a slide, unless the person turned that off.
    var autoOn = true;
    try { autoOn = localStorage.getItem("dkt-auto") !== "off"; } catch (e) { /* on by default */ }
    var wantCaptions = true;
    try { wantCaptions = localStorage.getItem("dkt-captions") !== "off"; } catch (e) { /* the default holds */ }
    root.classList.toggle("dkt-captions", wantCaptions);
    var auto = toggle(tr("Auto"), "auto", tr("Show the next slide when the narration ends"), autoOn, function (on) {
      try { localStorage.setItem("dkt-auto", on ? "on" : "off"); } catch (e) { /* kept for this visit only */ }
      dispatch({ type: "AUTO", on: on });
    });
    var cc = toggle(tr("Captions"), "cc", tr("Show the text of the narration"), wantCaptions, function (on) {
      root.classList.toggle("dkt-captions", on);
      try { localStorage.setItem("dkt-captions", on ? "on" : "off"); } catch (e) { /* kept for this visit only */ }
    });
    var notesButton = toggle(tr("Notes"), "notes", tr("Show the notes of the slide"), false, toggleNotes);
    var presenterButton = button(tr("Presenter"), openPresenter);
    presenterButton.title = tr("Open the presenter window");
    presenterButton.className += " dkt-slides-presenter";
    var close = button(tr("Close"), function () {
      dispatch({ type: "LEAVE" });
    });
    // A deck without narration has nothing to play, and a deck without caption nothing to show under the slide.
    playButton.hidden = !narrated;
    auto.hidden = !narrated;
    cc.hidden = !captioned;
    root.classList.toggle("dkt-captioned", captioned);
    var transport = make("div", "dkt-slides-transport");
    [rewind, previous, playButton, next, count, status].forEach(function (node) {
      transport.appendChild(node);
    });
    var toggles = make("div", "dkt-slides-toggles");
    [auto, cc, notesButton, presenterButton, close].forEach(function (node) {
      toggles.appendChild(node);
    });
    bar.appendChild(transport);
    bar.appendChild(toggles);
    root.insertBefore(bar, root.firstChild);
    root.insertBefore(progress, bar);
    root.appendChild(caption);
    var meta = list.length + (list.length === 1 ? tr(" slide") : tr(" slides")) + (narrated ? tr(" · with voice") : "");
    open.innerHTML = '<svg viewBox="0 0 24 24" aria-hidden="true" focusable="false"><path d="M7 4.5v15l13-7.5z"/></svg>' +
      '<span class="dkt-slides-label">' + tr("Present") + '</span><span class="dkt-slides-meta"></span>';
    open.querySelector(".dkt-slides-meta").textContent = meta;
    open.setAttribute("aria-label", tr("Present, ") + meta);
    entry.appendChild(open);
    root.parentNode.insertBefore(entry, root);

    // The presenter window: the slide, its notes, the next slide and the time, kept in step with this page.
    // The 2 pages talk over a channel named by the address of the deck, so that nothing leaves the browser.
    var channel = typeof BroadcastChannel === "function" ? new BroadcastChannel("dkt-slides:" + location.pathname) : null;
    if (channel) {
      life.stop(function () {
        channel.close();
      });
    }
    function announce(full) {
      if (!channel || !state) return;
      var message = { kind: "state", slide: state.slide, count: list.length };
      if (full) {
        message.titles = titles;
        message.notes = list.map(function (slide) {
          var node = slide.querySelector(".slide-notes");
          return node ? node.innerHTML : "";
        });
      }
      channel.postMessage(message);
    }
    if (channel) {
      channel.onmessage = function (event) {
        var m = event.data || {};
        if (m.kind === "hello") announce(true);
        else if (m.kind === "cmd") {
          if (!state.presenting && m.type !== "NEXT" && m.type !== "PREV") return;
          dispatch(m.type === "GOTO" ? { type: "GOTO", slide: m.slide } : { type: m.type });
        }
      };
    }
    var PRESENTER = '<!doctype html><meta charset="utf-8"><title>' + tr("Presenter") + '</title>' +
      '<style>body{margin:0;font:16px/1.5 system-ui,sans-serif;background:#10161a;color:#e6edf0;display:grid;grid-template-rows:auto 1fr auto;height:100vh}' +
      'header,footer{display:flex;gap:12px;align-items:center;padding:10px 16px;background:#182127}header b{font-size:20px}' +
      '#timer{margin-left:auto;font:600 22px ui-monospace,monospace}main{display:grid;grid-template-columns:2fr 1fr;gap:16px;padding:16px;min-height:0}' +
      '#notes{overflow:auto;font-size:22px;line-height:1.5}#notes:empty:before{content:' + JSON.stringify(tr("No notes for this slide.")) + ';color:#8aa0a8}' +
      'aside{border-left:1px solid #2a3a42;padding-left:16px}small{display:block;color:#8aa0a8;text-transform:uppercase;letter-spacing:.08em;font-size:12px}' +
      'button{font:inherit;color:inherit;background:#22313a;border:1px solid #3a4f5a;border-radius:8px;padding:8px 16px;cursor:pointer}button:hover{border-color:#6fb3c7}' +
      '</style><header><b id="at">-</b><span id="title"></span><span id="timer">0:00</span></header>' +
      '<main><section><small>' + tr("Notes") + '</small><div id="notes"></div></section><aside><small>' + tr("Next") + '</small><p id="next"></p></aside></main>' +
      '<footer><button id="prev">' + tr("Previous") + '</button><button id="nextb">' + tr("Next") + '</button><button id="reset">' + tr("Reset the timer") + '</button></footer>' +
      '<script>' +
      'var ch=new BroadcastChannel("dkt-slides:"+(window.opener?window.opener.location.pathname:""));var data={titles:[],notes:[]},cur=0,count=0,t0=Date.now();' +
      'function show(){document.getElementById("at").textContent=(cur+1)+" / "+count;document.getElementById("title").textContent=data.titles[cur]||"";' +
      'document.getElementById("notes").innerHTML=data.notes[cur]||"";document.getElementById("next").textContent=cur+1<count?data.titles[cur+1]:' + JSON.stringify(tr("The end of the deck")) + '}' +
      'ch.onmessage=function(e){var m=e.data;if(m.kind!=="state")return;if(m.titles)data=m;cur=m.slide;count=m.count;show()};' +
      'ch.postMessage({kind:"hello"});' +
      'function cmd(t){ch.postMessage({kind:"cmd",type:t})}' +
      'document.getElementById("prev").onclick=function(){cmd("PREV")};document.getElementById("nextb").onclick=function(){cmd("NEXT")};' +
      'document.getElementById("reset").onclick=function(){t0=Date.now()};' +
      'document.addEventListener("keydown",function(e){if(e.key==="ArrowRight"||e.key===" "||e.key==="PageDown")cmd("NEXT");else if(e.key==="ArrowLeft"||e.key==="PageUp")cmd("PREV");else return;e.preventDefault()});' +
      'setInterval(function(){var s=Math.floor((Date.now()-t0)/1000);document.getElementById("timer").textContent=Math.floor(s/60)+":"+String(s%60).padStart(2,"0")},500);' +
      '<\/script>';
    function openPresenter() {
      if (!channel) return;
      var win = window.open("", "dkt-presenter", "width=980,height=620");
      if (!win) return;
      win.document.open();
      win.document.write(PRESENTER);
      win.document.close();
    }

    // The keys of the presentation.
    // A key typed in a field, a key with a modifier and a key that a widget of the slide took stay theirs.
    var KEYS = {
      ArrowRight: "NEXT", PageDown: "NEXT", " ": "NEXT", ArrowDown: "NEXT",
      ArrowLeft: "PREV", PageUp: "PREV", ArrowUp: "PREV",
      k: "PLAY", p: "PLAY", Escape: "LEAVE"
    };
    var listen = { signal: life.signal };
    document.addEventListener("keydown", function (event) {
      if (!state || !state.presenting) return;
      if (event.defaultPrevented || event.isComposing || event.ctrlKey || event.metaKey || event.altKey) return;
      var target = event.target && event.target.closest ? event.target : null;
      var typing = target && (target.isContentEditable || target.closest("input, textarea, select, [contenteditable]:not([contenteditable=\"false\"])"));
      if (typing && event.key !== "Escape") return;
      // Space presses the button that holds the focus.
      if (event.key === " " && target && target.closest("button, a[href], summary, [role=\"button\"]")) return;
      var held = event.key === "k" || event.key === "p" || event.key === "n";
      if (held && event.repeat) {
        event.preventDefault();
        return;
      }
      if (event.key === "Home") dispatch({ type: "GOTO", slide: 0 });
      else if (event.key === "End") dispatch({ type: "GOTO", slide: list.length - 1 });
      else if (event.key === "n") toggleNotes(!root.classList.contains("dkt-notes"));
      else if (event.key === "s") openPresenter();
      else if (KEYS[event.key]) dispatch({ type: KEYS[event.key] });
      else return;
      event.preventDefault();
    }, listen);
    // The touches of the presentation: a swipe or a tap on a half of the slide moves as the arrows do.
    // A touch that starts on a control, on a link or in a box that scrolls to the side stays theirs.
    var OWN_TOUCH = "a[href], button, input, select, textarea, summary, label, video, audio, [role=\"button\"], [contenteditable]";
    function scrollsSideways(node) {
      for (; node && node !== root; node = node.parentElement) {
        var overflow = getComputedStyle(node).overflowX;
        if ((overflow === "auto" || overflow === "scroll") && node.scrollWidth > node.clientWidth + 1) return true;
      }
      return false;
    }
    var touch = null;
    root.addEventListener("touchstart", function (event) {
      touch = null;
      if (!state || !state.presenting || event.touches.length !== 1) return;
      var target = event.target && event.target.closest ? event.target : null;
      if (!target || !target.closest(".slide") || target.closest(OWN_TOUCH) || scrollsSideways(target)) return;
      var finger = event.touches[0];
      touch = { x: finger.clientX, y: finger.clientY, at: Date.now() };
    }, { passive: true });
    root.addEventListener("touchend", function (event) {
      if (!touch || !Core || !state || !state.presenting) return;
      var finger = event.changedTouches[0];
      var box = root.getBoundingClientRect();
      var type = Core.gesture({
        dx: finger.clientX - touch.x, dy: finger.clientY - touch.y, ms: Date.now() - touch.at,
        x: finger.clientX - box.left, width: box.width
      });
      touch = null;
      if (!type) return;
      // A touch that moves the deck makes no click on the slide that comes.
      event.preventDefault();
      dispatch({ type: type });
    });
    root.addEventListener("touchcancel", function () {
      touch = null;
    });
    document.addEventListener("fullscreenchange", function () {
      if (!document.fullscreenElement && state && state.presenting) dispatch({ type: "LEAVE" });
    }, listen);
    // Print gives the page as it reads outside the presentation, every slide with every part.
    window.addEventListener("beforeprint", function () {
      if (!state || !state.presenting) return;
      root.classList.remove("dkt-presenting");
      document.documentElement.classList.remove("dkt-presenting");
    }, listen);
    window.addEventListener("afterprint", function () {
      if (!state || !state.presenting) return;
      root.classList.add("dkt-presenting");
      document.documentElement.classList.add("dkt-presenting");
    }, listen);
    // A presentation in a tab that hides is paused, and waits for Play.
    document.addEventListener("visibilitychange", function () {
      if (document.hidden) dispatch({ type: "HIDE" });
    }, listen);

    // The sound: a Sound button and a volume in the bar, and the buttons of its channels once it is on.
    function addSound() {
      if (!window.DktSound) return;
      var theme = root.getAttribute("data-sound");
      var audio = window.DktSound.create({ seeking: false }, files);
      audio.theme(theme || "none");
      var channels = ["fx"];
      if (files.music) channels.push("music");
      if (narrated) channels.push("voice");
      var ctl = window.DktSound.controls({}, theme ? channels : channels.slice(1));
      ctl.nodes.slice().reverse().forEach(function (node) {
        bar.insertBefore(node, bar.firstChild);
      });
      soundButton = ctl.snd;
      voiceButton = ctl.buttons.voice || null;
      window.DktSound.bind(audio, { button: ctl.snd, slider: ctl.vol, channels: ctl.buttons, rate: ctl.rate, root: document, signal: life.signal });
      sound = audio;
      // The handlers of `bind` run first, so the sound is already on or off when the machine hears of it.
      ctl.snd.addEventListener("click", function () {
        dispatch({ type: "SOUND", on: audio.enabled });
      });
      if (voiceButton) {
        voiceButton.addEventListener("click", function () {
          dispatch({ type: "VOICE", on: audio.channelOn("voice") });
        });
      }
      document.addEventListener("dkt-sound", function (event) {
        if (event.detail.from !== ctl.snd) dispatch({ type: "SOUND", on: audio.enabled });
      }, listen);
      document.addEventListener("dkt-sound-channel", function (event) {
        if (event.detail.from !== ctl.snd && event.detail.name === "voice") dispatch({ type: "VOICE", on: audio.channelOn("voice") });
      }, listen);
    }
    // Unmount leaves the presentation, and stops its voice, its timer and its sound.
    var leaving = false;
    life.stop(function () {
      leaving = true;
      Core = null;
      queue.length = 0;
      clearTimeout(timer);
      if (voice) voice.stop();
      voice = null;
      if (state && state.presenting) closed();
      if (sound) sound.close();
    });
    function ready() {
      if (!window.DktSlides || leaving) return;
      Core = window.DktSlides;
      state = Core.initial({ auto: autoOn });
      addSound();
      render(null, { type: "LOAD" });
      var at = /^#slide-(\d+)$/.exec(location.hash);
      if (pending !== null) dispatch({ type: "ENTER", slide: pending });
      else if (at) dispatch({ type: "ENTER", slide: Number(at[1]) - 1 });
    }
    if (!script) return;
    var audible = !!root.getAttribute("data-sound") || Object.keys(files).length > 0;
    loadAssets(audible ? ["sound.css"] : [], audible ? ["slides-core.js", "sound.js"] : ["slides-core.js"], ready);
  }

  // Starts the content of `root`: the copy buttons, the menus of names, the slides and the widgets,
  // then what the other scripts add, which are loaded when the content needs them.
  function start(root, life) {
    copyButtons(root);
    choices(root, life);
    slides(root, life);
    var later = [];
    Array.prototype.forEach.call(root.querySelectorAll(".dkt-widget"), function (node) {
      if (builders[node.getAttribute("data-widget")]) build(node);
      else later.push(node);
    });
    uses.forEach(function (use) {
      use(root, life);
    });
    if (!script) return;
    if (root.querySelector(".dkt-scenes")) loadScenes();
    if (!later.length) return;
    loadFile("widgets-extra.js").then(function () {
      if (mounted.get(root) !== life) return;
      later.forEach(build);
      copyButtons(root);
    });
  }

  // Starts the content of an element that a page holds or that an application inserts.
  // An element mounted already, or inside one, is left as it is.
  function mount(root) {
    if (!root || !root.querySelectorAll) return;
    var inside = false;
    mounted.forEach(function (life, other) {
      if (other.contains(root)) inside = true;
    });
    if (inside) return;
    var life = makeLife();
    mounted.set(root, life);
    var table = root.querySelector("script.dkt-strings");
    if (table) readWords(table);
    // The style sheet of a fragment holds the styles that its markup leaves out for a strict policy.
    var sheet = root.getAttribute("data-dkt-css");
    if (sheet && script) loadFile(sheet);
    start(root, life);
  }

  // Stops the sounds, the timers and the listeners of an element that `mount` started, and leaves full screen.
  // An application calls it before it removes the element.
  function unmount(root) {
    var life = mounted.get(root);
    if (!life) return;
    mounted.delete(root);
    life.end();
  }

  // Runs `fn(root, life)` on every element mounted and on each one mounted later.
  // A script that the content loads adds itself with it.
  function use(fn) {
    uses.push(fn);
    mounted.forEach(function (life, root) {
      fn(root, life);
    });
  }

  // The widgets that another file builds, which a page loads only when it holds one.
  window.dkt = {
    builders: builders,
    make: make,
    button: button,
    load: load,
    save: save,
    progress: progress,
    icon: icon,
    iconButton: iconButton,
    script: script,
    copyButtons: copyButtons,
    tr: tr,
    lifeOf: lifeOf,
    use: use,
    mount: mount,
    unmount: unmount,
  };

  // At load, every element `.dkt` of the page is mounted, the outer one of 2 nested.
  // A page of an application that holds none yet mounts its fragments when it inserts them.
  function startPage() {
    var roots = Array.prototype.filter.call(document.querySelectorAll(".dkt"), function (node) {
      return !(node.parentElement && node.parentElement.closest(".dkt"));
    });
    roots.forEach(mount);
    if (script && document.querySelector('meta[name="dkt-previews"]')) {
      loadFile("widgets-extra.js").then(function () {
        if (dkt.startPreviews) dkt.startPreviews();
      });
    }
  }

  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", startPage);
  else startPage();
})();
