// sim.js: event list + detail pane for Simulation mode.
export const PROTO_COLORS = { ICMP: '#2f9e44', ARP: '#e8890c', STP: '#7b61d1', DTP: '#8a6d3b', CDP: '#0b9ec4', DHCP: '#d6336c', SSH: '#c2255c', TCP: '#2f6fed', UDP: '#12a4a4' };
export const protoColor = (p) => PROTO_COLORS[p] || '#6b7a8c';
const MAX = 600;

export class SimPanel {
  constructor(root, nameOf) {
    this.root = root; this.nameOf = nameOf; this.rows = []; this.sel = null;
    this.tbody = root.querySelector('tbody'); this.detail = root.querySelector('.detail');
    this.tbody.addEventListener('click', (e) => { const tr = e.target.closest('tr'); if (tr) this.select(tr); });
    this.tbody.addEventListener('keydown', (e) => { if ((e.key === 'Enter' || e.key === ' ') && e.target.closest('tr')) { e.preventDefault(); this.select(e.target.closest('tr')); } });
    this.scroller = root.querySelector('.evwrap');
  }
  add(events) {
    if (!events.length) return;
    const atEnd = this.scroller.scrollTop + this.scroller.clientHeight >= this.scroller.scrollHeight - 30;
    const f = document.createDocumentFragment();
    for (const ev of events) {
      const tr = document.createElement('tr'); tr.tabIndex = 0; tr._ev = ev;
      if (ev.dropped) tr.className = 'dropped';
      const cells = [Number(ev.t).toFixed(3), this.nameOf(ev.from), this.nameOf(ev.to), ev.proto, ev.summary + (ev.dropped ? ' (dropped' + (ev.reason ? ': ' + ev.reason : '') + ')' : '')];
      cells.forEach((c, i) => { const td = document.createElement('td'); td.textContent = c; if (i === 3) { td.className = 'proto'; td.style.setProperty('--pc', protoColor(ev.proto)); } tr.append(td); });
      f.append(tr);
    }
    this.tbody.append(f);
    while (this.tbody.rows.length > MAX) this.tbody.deleteRow(0);
    if (atEnd) this.scroller.scrollTop = this.scroller.scrollHeight;
  }
  select(tr) {
    if (this.sel) this.sel.classList.remove('sel');
    this.sel = tr; tr.classList.add('sel');
    const ev = tr._ev; this.detail.textContent = '';
    const hd = document.createElement('div'); hd.className = 'dh'; hd.textContent = `${this.nameOf(ev.from)} ${ev.fromPort || ''}  ->  ${this.nameOf(ev.to)} ${ev.toPort || ''}  (${ev.proto}, t=${Number(ev.t).toFixed(3)} ms)`;
    this.detail.append(hd);
    for (const l of ev.layers || []) { const d = document.createElement('div'); d.className = 'layer'; d.textContent = l; this.detail.append(d); }
  }
  clear() { this.tbody.textContent = ''; this.sel = null; this.detail.textContent = 'Select an event to see its layers.'; }
}
