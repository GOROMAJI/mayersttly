(() => {
  const tau = 2*Math.PI;
  window.registerBinaryScene('eye', {
    aspect: 2.36,
    blink(t) {
      // Two slightly different pauses in each cycle. Close faster than reopening.
      const phase = t % 9.7;
      const elapsed = phase - (phase >= 8.4 ? 8.4 : 3.1);
      if (elapsed < 0 || elapsed >= .46) return 0;
      const v = Math.min(1, elapsed / .15, (.46-elapsed) / .23);
      return v*v*(3-2*v);
    },
    tone(x,y,closed=0,pupil=undefined) {
      const u = Math.abs(x)/1.14;
      if (u >= 1) return 0;
      const arch = 1-Math.pow(u,1.65);
      const top = (-.423+.623*closed)*arch;
      const bottom = (.385-.185*closed)*arch;
      if (Math.abs(y-top+.07*arch)<.013 && u<.95) return 5;
      if (Math.abs(y-top)<.026 || Math.abs(y-bottom)<.018) return 11;
      if (y<top || y>bottom) return 0;
      if (pupil !== undefined) return pupil;
      return Math.round(3+6*arch*(1-Math.min(1,Math.abs(y)*2)));
    },
    overlay(x,y,t,background) {
      if (Math.abs(x)>.345 || Math.abs(y)>.345) return background;
      const r = Math.hypot(x,y);
      if (r>.345) return background;
      if (r>.32) return 10;
      if (r<.047) return 15;
      // Fold into eight equal sectors. One bead and one spoke per sector.
      const angle = Math.atan2(y,x)-tau*t;
      const a = angle - Math.round(angle*8/tau)*tau/8;
      const dx = r*Math.cos(a)-.258, dy = r*Math.sin(a);
      if (dx*dx+dy*dy<.00265) return 15;
      if (Math.abs(r-.171)<.017) return 13;
      if (r<.258 && Math.abs(dy)<.016) return 14;
      return 0;
    }
  });
})();
