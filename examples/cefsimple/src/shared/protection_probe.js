(function(report) {
    "use strict";
    const tracks = new Map();
    let previous, forms = false, focus = false, timer, last = -Infinity;
    function publish() {
        let audio = false, video = false, share = false;
        for (const [track, display] of tracks) {
            if (track.readyState === "ended") { tracks.delete(track); continue; }
            if (display) share = true;
            else if (track.kind === "audio") audio = true;
            else if (track.kind === "video") video = true;
        }
        const flags = [audio, video, share, forms, focus];
        if (previous && flags.every((v,i) => v === previous[i])) return;
        previous = flags;
        report(...flags);
    }
    const devices = navigator.mediaDevices;
    for (const name of ["getUserMedia", "getDisplayMedia"]) {
        try {
            const original = devices?.[name];
            if (typeof original !== "function") continue;
            devices[name] = function(...args) {
                const result = Reflect.apply(original, this, args);
                result.then(stream => {
                    for (const track of stream.getTracks()) {
                        tracks.set(track, name === "getDisplayMedia");
                        track.addEventListener("ended", publish, {once:true});
                    }
                    publish(); watch();
                }, () => {});
                return result;
            };
        } catch {}
    }
    // stop() does not fire ended. Poll only while a capture exists.
    let watching = false;
    function watch() {
        if (watching || !tracks.size) return;
        watching = true;
        setTimeout(function tick() {
            publish();
            if (tracks.size) setTimeout(tick, 1000);
            else watching = false;
        }, 1000);
    }
    function editable(e) {
        return e && !e.disabled && !e.readOnly && (e.isContentEditable ||
            e.matches("textarea,select,input:not([type=hidden])"));
    }
    function filled(e) {
        if (!editable(e) || e.closest("[hidden]") || !e.getClientRects().length ||
            getComputedStyle(e).visibility === "hidden") return false;
        if (e.isContentEditable) return e.innerText.length > 0;
        if (e.tagName === "INPUT") {
            if (["button","reset","submit","image"].includes(e.type)) return false;
            if (["checkbox","radio"].includes(e.type)) return e.checked;
        }
        return e.value !== "";
    }
    function scan() {
        timer = undefined;
        last = performance.now();
        forms = false;
        for (const e of document.querySelectorAll("input,textarea,select,[contenteditable]")) {
            if (filled(e)) { forms = true; break; }
        }
        publish();
    }
    function schedule() {
        if (timer !== undefined) return;
        const wait = 1000 - (performance.now() - last);
        if (wait <= 0) scan();
        else timer = setTimeout(scan, Math.ceil(wait));
    }
    function focused() {
        focus = !!(document.hasFocus() && editable(document.activeElement));
        publish();
    }
    // Mark a first edit immediately. Full DOM scans remain rate limited.
    window.addEventListener("input", event => {
        if (!forms && event.isTrusted && event.target instanceof Element && filled(event.target)) {
            forms = true;
            publish();
        }
        schedule();
    }, true);
    for (const event of ["DOMContentLoaded","change","reset","visibilitychange","pageshow","load"])
        window.addEventListener(event,schedule,true);
    for (const event of ["focus","blur","focusin","focusout","visibilitychange"])
        window.addEventListener(event,focused,true);
    if (document.readyState !== "loading") schedule();
    focused();
})
