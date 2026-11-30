import React, { useEffect, useMemo, useState } from 'react'
import { api, downloadCsv, printTarget } from './api'

type Row = Record<string, any>
type Column = { key: string; title: string; width?: string; align?: 'right' | 'left'; format?: 'int'; group?: string }

const money = (v: any) => {
  if (v === null || v === undefined || v === '') return ''
  const n = typeof v === 'number' ? v : Number(v)
  return Number.isFinite(n)
    ? n.toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 })
    : String(v)
}

function DataTable({ rows, columns, onRowClick, empty, footer }: {
  rows: Row[]; columns: Column[]; onRowClick?: (r: Row) => void; empty?: string; footer?: Row
}) {
  const [sort, setSort] = useState<{ key: string; asc: boolean } | null>(null)
  const display = useMemo(() => {
    if (!sort) return rows
    return [...rows].sort((a, b) => {
      const x = a[sort.key], y = b[sort.key]
      if (x == null && y == null) return 0
      if (x == null) return -1
      if (y == null) return 1
      const c = typeof x === 'number' && typeof y === 'number' ? x - y : String(x).localeCompare(String(y))
      return sort.asc ? c : -c
    })
  }, [rows, sort])
  if (!rows.length) return <div className="empty">{empty || 'No records.'}</div>
  // Distribute columns proportionally to the available width so lists never
  // overflow horizontally, regardless of the detail panel being open.
  const weights = columns.map(c => {
    const n = parseFloat(c.width || '')
    return Number.isFinite(n) && n > 0 ? n : 100
  })
  const total = weights.reduce((a, b) => a + b, 0)
  const groups: { label: string; count: number }[] = []
  columns.forEach(c => {
    const label = c.group || ''
    if (groups.length && groups[groups.length - 1].label === label) groups[groups.length - 1].count++
    else groups.push({ label, count: 1 })
  })
  const grouped = groups.some(g => g.label)
  return (
    <div className="table-wrap">
      <table>
        <colgroup>{columns.map((c, i) => (
          <col key={c.key} style={{ width: `${(weights[i] / total * 100).toFixed(3)}%` }} />
        ))}</colgroup>
        <thead className={grouped ? 'grouped' : ''}>
          {grouped && <tr>{groups.map((g, i) => (
            <th key={i} colSpan={g.count}>{g.label}</th>
          ))}</tr>}
          <tr>
            {columns.map(c => (
              <th key={c.key} style={{ textAlign: c.align || 'left' }}
                  onClick={() => setSort(s => s?.key === c.key ? { key: c.key, asc: !s.asc } : { key: c.key, asc: true })}>
                {c.title}{sort?.key === c.key ? (sort.asc ? ' ▲' : ' ▼') : ''}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {display.map((r, i) => (
            <tr key={i} onClick={() => onRowClick?.(r)} className={onRowClick ? 'clickable' : ''}>
              {columns.map(c => (
                <td key={c.key} style={{ textAlign: c.align || 'left' }} title={String(r[c.key] ?? '')}>
                  {c.format === 'int' ? String(Math.trunc(Number(r[c.key]) || 0))
                    : c.align === 'right' ? money(r[c.key]) : (r[c.key] ?? '')}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
        {footer && <tfoot><tr>{columns.map(c => (
          <td key={c.key} style={{ textAlign: c.align || 'left', fontWeight: 600 }}>
            {c.format === 'int' ? String(Math.trunc(Number(footer[c.key]) || 0))
              : c.align === 'right' ? money(footer[c.key]) : (footer[c.key] ?? '')}
          </td>
        ))}</tr></tfoot>}
      </table>
    </div>
  )
}

function Field({ label, value, onChange, type = 'text', disabled, span }: {
  label: string; value: any; onChange?: (v: string) => void; type?: string; disabled?: boolean; span?: number
}) {
  return (
    <label className="field" style={span ? { gridColumn: `span ${span}` } : undefined}>
      {label && <span>{label}</span>}
      <input type={type} value={value ?? ''} disabled={disabled}
        onChange={e => onChange?.(e.target.value)} />
    </label>
  )
}

function FormSection({ title, children }: { title: string; children: React.ReactNode }) {
  return <div className="form-section">
    <h4>{title}</h4>
    <div className="form-grid">{children}</div>
  </div>
}

/** Two mutually exclusive checkboxes; unchecking the last one checks the other. */
function ActiveToggles({ activeChecked, inactiveChecked, activeLabel, inactiveLabel,
  activeCount, inactiveCount, onChange }: {
  activeChecked: boolean; inactiveChecked: boolean; activeLabel: string; inactiveLabel: string;
  activeCount: number; inactiveCount: number;
  onChange: (v: { active: boolean; inactive: boolean }) => void
}) {
  return <>
    <label className="check"><input type="checkbox" checked={activeChecked}
      onChange={e => {
        const a = e.target.checked
        onChange({ active: a, inactive: a || inactiveChecked ? inactiveChecked : true })
      }} /> {activeLabel}: <b>{activeCount}</b></label>
    <label className="check"><input type="checkbox" checked={inactiveChecked}
      onChange={e => {
        const b = e.target.checked
        onChange({ active: activeChecked || b ? activeChecked : true, inactive: b })
      }} /> {inactiveLabel}: <b>{inactiveCount}</b></label>
  </>
}

function sixMonthsAgo(): string {
  const d = new Date()
  d.setDate(1)
  d.setMonth(d.getMonth() - 6)
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-01`
}

function Filters({ fields, onChange, initial }: { fields: { key: string; label: string; type?: string }[]; onChange: (f: Row) => void; initial?: Row }) {
  const [values, setValues] = useState<Row>(initial || {})
  return (
    <div className="filters">
      {fields.map(f => (
        <label key={f.key} className="field">
          <span>{f.label}</span>
          <input type={f.type || 'text'} value={values[f.key] || ''} onChange={e => {
            const next = { ...values, [f.key]: e.target.value }
            setValues(next); onChange(next)
          }} onKeyDown={e => { if (e.key === 'Enter') onChange(values) }} />
        </label>
      ))}
    </div>
  )
}

function Customers() {
  const [rows, setRows] = useState<Row[]>([])
  const [sel, setSel] = useState<Row | null>(null)
  const [msg, setMsg] = useState('')
  const load = (f: Row = {}) => api('/customers?' + new URLSearchParams(f)).then(setRows).catch(e => setMsg(String(e)))
  useEffect(() => { load() }, [])
  const listColumns: Column[] = [
    { key: 'cust', title: 'Code', width: '100px' }, { key: 'name', title: 'Name', width: '260px' },
    { key: 'phone1', title: 'Phone', width: '150px' }, { key: 'fax', title: 'Fax', width: '150px' },
    { key: 'contact1', title: 'Contact', width: '160px' }]
  return <div className="page-full">
    <h2>Customers</h2>
    <div className="search-row">
      <Filters fields={[{ key: 'code', label: 'Code' }, { key: 'name', label: 'Name' }, { key: 'phone', label: 'Phone' }]} onChange={load} />
      <div className="toolbar"><button onClick={() => load()}>Find</button>
        <button onClick={() => downloadCsv('customers.csv', rows, listColumns)}>CSV</button><button onClick={() => printTarget('list')}>Print</button></div>
    </div>
    <div className="master-detail">
      <div className="list-pane">
        <DataTable rows={rows} columns={listColumns} onRowClick={r => setSel({ ...r })} />
      </div>
      {sel && <div className="detail-pane">
        <div className="detail-title"><h3>Customer: {sel.cust}</h3>
          <span><button onClick={() => printTarget('detail')}>Print</button>
          <button onClick={() => setSel(null)}>Close</button></span></div>
        <FormSection title="Customer">
          <Field label="Customer Code" value={sel.cust} span={3} disabled />
          <Field label="Name" value={sel.name} span={9} disabled />
        </FormSection>
        <FormSection title="Billing Address">
          <Field label="" value={sel.sold_addr1} span={12} disabled />
          <Field label="" value={sel.sold_addr2} span={12} disabled />
          <Field label="" value={sel.sold_addr3} span={12} disabled />
          <Field label="Postal Code" value={sel.sold_pcode} span={4} disabled />
        </FormSection>
        <FormSection title="Ship To Address">
          <Field label="" value={sel.ship_addr1} span={12} disabled />
          <Field label="" value={sel.ship_addr2} span={12} disabled />
          <Field label="" value={sel.ship_addr3} span={12} disabled />
          <Field label="Postal Code" value={sel.ship_pcode} span={4} disabled />
        </FormSection>
        <FormSection title="Contacts">
          <Field label="Contact 1" value={sel.contact1} span={6} disabled />
          <Field label="Phone" value={sel.phone1} span={3} disabled />
          <Field label="Fax" value={sel.fax} span={3} disabled />
          <Field label="eMail Address" value={sel.email} span={9} disabled />
          <Field label="Contact 2" value={sel.contact2} span={6} disabled />
          <Field label="Phone" value={sel.phone2} span={3} disabled />
        </FormSection>
        <FormSection title="Comments">
          <Field label="" value={sel.comment1} span={12} disabled />
          <Field label="" value={sel.comment2} span={12} disabled />
        </FormSection>
      </div>}
    </div>
    {msg && <div className="msg">{msg}</div>}
  </div>
}

function Items() {
  const [rows, setRows] = useState<Row[]>([])
  const [sel, setSel] = useState<Row | null>(null)
  const [msg, setMsg] = useState('')
  const load = (f: Row = {}) => api('/items?' + new URLSearchParams(f)).then(setRows).catch(e => setMsg(String(e)))
  useEffect(() => { load() }, [])
  const mea = (l: any, w: any, h: any, wt: any) => `(${l} x ${w} x ${h})  Wt:${wt}`
  const listColumns: Column[] = [
    { key: 'item', title: 'Code', width: '110px' }, { key: 'status', title: 'Status', width: '60px' },
    { key: 'descrip', title: 'Description', width: '320px' },
    { key: 'price', title: 'Price', width: '90px', align: 'right' }, { key: 'ohqty', title: 'On hand', width: '80px', align: 'right', format: 'int' },
    { key: 'boqty', title: 'B/O', width: '70px', align: 'right', format: 'int' },
    { key: 'etqty1', title: 'ETA Qty', width: '75px', align: 'right', format: 'int' },
    { key: 'etarr1', title: 'ETA 1', width: '90px' }]
  return <div className="page-full">
    <h2>Items</h2>
    <div className="search-row">
      <Filters fields={[{ key: 'code', label: 'Code' }, { key: 'name', label: 'Description' }]} onChange={load} />
      <div className="toolbar"><button onClick={() => load()}>Find</button>
        <button onClick={() => downloadCsv('items.csv', rows, listColumns)}>CSV</button><button onClick={() => printTarget('list')}>Print</button></div>
    </div>
    <div className="master-detail">
      <div className="list-pane">
        <DataTable rows={rows} columns={listColumns} onRowClick={r => setSel({ ...r })} />
      </div>
      {sel && <div className="detail-pane">
        <div className="detail-title"><h3>Item: {sel.item}</h3>
          <span><button onClick={() => printTarget('detail')}>Print</button>
          <button onClick={() => setSel(null)}>Close</button></span></div>
        <FormSection title="Identity">
          <Field label="Item Code" value={sel.item} span={3} disabled />
          <Field label="Status" value={sel.status} span={2} disabled />
          <Field label="Product Line" value={sel.prodline} span={3} disabled />
          <Field label="Catagory" value={sel.catagory} span={4} disabled />
          <Field label="Description" value={sel.descrip} span={12} disabled />
          <Field label="Bar Code" value={sel.barcode} span={4} disabled />
          <Field label="Bar Code 2" value={sel.barcode2} span={4} disabled />
          <Field label="Catalog Page No." value={sel.catapage} span={4} disabled />
        </FormSection>
        <FormSection title="Pricing & Stock">
          <Field label="Price" value={sel.price} span={3} disabled />
          <Field label="Bulk Disc" value={sel.weight} span={3} disabled />
          <Field label="Case Pack" value={sel.casepack} span={3} disabled />
          <Field label="Display Qty" value={sel.dispqty} span={3} disabled />
          <Field label="On Hand Qty" value={sel.ohqty} span={3} disabled />
          <Field label="Back Order Qty" value={sel.boqty} span={3} disabled />
          <Field label="Min Order Qty" value={sel.minqty} span={3} disabled />
        </FormSection>
        <FormSection title="ETA">
          <Field label="ETA 1" value={sel.etarr1} span={3} disabled />
          <Field label="ETA 1 Qty" value={sel.etqty1} span={3} disabled />
          <Field label="ETA 1 Date" value={sel.etadate} span={6} disabled />
          <Field label="ETA 2" value={sel.etarr2} span={3} disabled />
          <Field label="ETA 2 Qty" value={sel.etqty2} span={3} disabled />
        </FormSection>
        <FormSection title="Measurements">
          <Field label="Carton Meas." value={mea(sel.gctnlen, sel.gctnwid, sel.gctnhgh, sel.gctnwt)} span={6} disabled />
          <Field label="Inner Meas." value={mea(sel.innlen, sel.innwid, sel.innhgh, sel.innwt)} span={6} disabled />
          <Field label="Item Meas." value={mea(sel.itemlen, sel.itemwid, sel.itemhgh, sel.itemwt)} span={6} disabled />
        </FormSection>
        <FormSection title="Comments">
          <Field label="" value={sel.comment1} span={12} disabled />
          <Field label="" value={sel.comment2} span={12} disabled />
          <Field label="" value={sel.comment3} span={12} disabled />
        </FormSection>
      </div>}
    </div>
    {msg && <div className="msg">{msg}</div>}
  </div>
}

function OrderDetail({ no }: { no: string }) {
  const [doc, setDoc] = useState<any>(null)
  const [gstRate, setGstRate] = useState(0.05)
  const [msg, setMsg] = useState('')
  useEffect(() => {
    Promise.all([api('/orders/' + encodeURIComponent(no)), api('/meta')])
      .then(([d, m]: any[]) => { setDoc(d); setGstRate(m.gst_rate ?? 0.05) })
      .catch(e => setMsg(String(e)))
  }, [no])
  if (!doc) return <div className="msg">{msg || 'Loading…'}</div>
  const h = doc.header || {}
  const lines = doc.lines || []
  const r2 = (x: number) => Math.floor(x * 100 + 0.5) / 100
  const subtotal = r2(lines.reduce((s: number, l: any) => s + l.ordqty * l.price, 0))
  const gst = r2(subtotal * gstRate)
  const total = r2(subtotal + gst)
  return <>
    <FormSection title="Order">
      <Field label="Order Ref No." value={h.refno} span={3} disabled />
      <Field label="Order Date" value={h.refdate} span={3} disabled />
      <Field label="Cust Order No." value={h.cordno} span={6} disabled />
      <Field label="Customer Code" value={h.cust} span={3} disabled />
      <Field label="Name" value={h.cname} span={6} disabled />
    </FormSection>
    <FormSection title="Shipping">
      <Field label="Ship Via" value={h.cship} span={6} disabled />
      <Field label="Exp Shp Date" value={h.shpdate} span={3} disabled />
      <Field label="Last Shp Date" value={h.lstdte} span={3} disabled />
      <Field label="Payment Terms" value={h.cterm} span={6} disabled />
      <Field label="F.O.B." value={h.cfob} span={6} disabled />
    </FormSection>
    <FormSection title="Remark">
      <Field label="" value={h.comment1} span={12} disabled />
    </FormSection>
    <h4>Lines</h4>
    <div className="table-wrap order-lines">
      <table><colgroup><col style={{ width: '20%' }} /><col style={{ width: '9%' }} /><col style={{ width: '9%' }} /><col style={{ width: '9%' }} /><col style={{ width: '30%' }} /><col style={{ width: '11%' }} /><col style={{ width: '12%' }} /></colgroup>
        <thead><tr><th>Item Code</th><th>Ord</th><th>Shp</th><th>B/O</th><th>Description</th><th>Price</th><th>Subtotal</th></tr></thead>
        <tbody>{lines.map((l: any, i: number) => <tr key={i}>
          <td title={l.item}>{l.item}</td>
          <td style={{ textAlign: 'right' }}>{l.ordqty}</td>
          <td style={{ textAlign: 'right' }}>{l['shpqty']}</td>
          <td style={{ textAlign: 'right' }}>{l.boqty}</td>
          <td title={l.descrip}>{l.descrip}</td>
          <td style={{ textAlign: 'right' }}>{money(l.price)}</td>
          <td style={{ textAlign: 'right' }}>{money(l.ordqty * l.price)}</td>
        </tr>)}</tbody></table>
    </div>
    <div className="toolbar order-totals">
      <span>Items: <b>{lines.length}</b></span>
      <span>Subtotal: <b>{money(subtotal)}</b></span>
      <span>G.S.T. {(gstRate * 100).toFixed(0)}%: <b>{money(gst)}</b></span>
      <span>Total: <b>{money(total)}</b></span>
    </div>
  </>
}

function Orders({ year }: { year: number | null }) {
  const [rows, setRows] = useState<Row[]>([])
  const [no, setNo] = useState<string | null>(null)
  const [currentYear, setCurrentYear] = useState(true)
  const load = (f: Row = {}) => {
    const q: Row = { ...f }
    if (currentYear && year) {
      q.from = `${year}-01-01`
      q.to = `${year}-12-31`
    }
    return api('/orders?' + new URLSearchParams(q)).then(setRows)
  }
  useEffect(() => { load() }, [currentYear, year])
  const listColumns: Column[] = [
    { key: 'refno', title: 'Order No', width: '110px' }, { key: 'refdate', title: 'Date', width: '110px' },
    { key: 'cust', title: 'Customer', width: '100px' }, { key: 'cname', title: 'Name', width: '280px' },
    { key: 'cordno', title: 'Cust order no', width: '150px' }, { key: 'shpdate', title: 'Ship date' }]
  return <div className="page-full">
    <h2>Orders</h2>
    <div className="search-row">
      <Filters fields={[{ key: 'code', label: 'Order no' }, { key: 'customer', label: 'Customer' }, { key: 'name', label: 'Name' }, { key: 'cordno', label: 'Cust order no' }]} onChange={load} />
      <div className="toolbar">
        <label className="check"><input type="checkbox" checked={currentYear}
          onChange={e => setCurrentYear(e.target.checked)} /> Current year</label>
        <button onClick={() => load()}>Find</button>
        <button onClick={() => downloadCsv('orders.csv', rows, listColumns)}>CSV</button><button onClick={() => printTarget('list')}>Print</button></div>
    </div>
    <div className="master-detail">
      <div className="list-pane">
        <DataTable rows={rows} columns={listColumns} onRowClick={r => setNo(r.refno)} />
      </div>
      {no && <div className="detail-pane">
        <div className="detail-title"><h3>Reference order {no}</h3>
          <span><button onClick={() => printTarget('detail')}>Print</button>
          <button onClick={() => setNo(null)}>Close</button></span></div>
        <OrderDetail no={no} />
      </div>}
    </div>
  </div>
}

function OrderItems() {
  const [rows, setRows] = useState<Row[]>([])
  const [no, setNo] = useState<string | null>(null)
  const load = (f: Row = {}) => api('/order-items?' + new URLSearchParams(f)).then(setRows)
  useEffect(() => { load() }, [])
  const listColumns: Column[] = [
    { key: 'refno', title: 'Order', width: '110px' }, { key: 'refdate', title: 'Date', width: '110px' },
    { key: 'cust', title: 'Customer', width: '90px' }, { key: 'cname', title: 'Name', width: '220px' },
    { key: 'item', title: 'Item', width: '110px' }, { key: 'descrip', title: 'Description', width: '220px' },
    { key: 'ordqty', title: 'Order', align: 'right', width: '70px', format: 'int' },
    { key: 'shpqty', title: 'Shp', align: 'right', width: '70px', format: 'int' },
    { key: 'boqty', title: 'BO', align: 'right', width: '60px', format: 'int' },
    { key: 'price', title: 'Price', align: 'right', width: '80px' }]
  return <div className="page-full">
    <h2>Order items</h2>
    <div className="search-row">
      <Filters fields={[{ key: 'code', label: 'Order no' }, { key: 'customer', label: 'Customer code' }, { key: 'name', label: 'Customer name' }, { key: 'item', label: 'Item' }, { key: 'descrip', label: 'Item description' }]} onChange={load} />
      <div className="toolbar"><button onClick={() => load()}>Find</button>
        <button onClick={() => downloadCsv('order-items.csv', rows, listColumns)}>CSV</button><button onClick={() => printTarget('list')}>Print</button></div>
    </div>
    <div className="master-detail">
      <div className="list-pane">
        <DataTable rows={rows} columns={listColumns} onRowClick={r => setNo(r.refno)} />
      </div>
      {no && <div className="detail-pane">
        <div className="detail-title"><h3>Reference order {no}</h3>
          <span><button onClick={() => printTarget('detail')}>Print</button>
          <button onClick={() => setNo(null)}>Close</button></span></div>
        <OrderDetail no={no} />
      </div>}
    </div>
  </div>
}

function BackOrders() {
  const [rows, setRows] = useState<Row[]>([])
  const [no, setNo] = useState<string | null>(null)
  const load = (f: Row = {}) => api('/back-orders?' + new URLSearchParams(f)).then(setRows)
  useEffect(() => { load() }, [])
  const listColumns: Column[] = [
    { key: 'refno', title: 'Order', width: '110px' }, { key: 'refdate', title: 'Date', width: '110px' },
    { key: 'status', title: 'St', width: '50px' }, { key: 'item', title: 'Item', width: '110px' },
    { key: 'descrip', title: 'Description', width: '220px' },
    { key: 'ordqty', title: 'Order', align: 'right', width: '70px', format: 'int' },
    { key: 'boqty', title: 'BO', align: 'right', width: '60px', format: 'int' },
    { key: 'stock', title: 'Stock', align: 'right', width: '70px', format: 'int' },
    { key: 'eta', title: 'ETA', width: '90px' }, { key: 'cordno', title: 'Cust order no', width: '130px' }]
  return <div className="page-full">
    <h2>Back orders</h2>
    <div className="search-row">
      <Filters fields={[{ key: 'customer', label: 'Customer code' }, { key: 'name', label: 'Customer name' }, { key: 'item', label: 'Item' }, { key: 'descrip', label: 'Item description' }]} onChange={load} />
      <div className="toolbar"><button onClick={() => load()}>Find</button>
        <button onClick={() => downloadCsv('back-orders.csv', rows, listColumns)}>CSV</button><button onClick={() => printTarget('list')}>Print</button></div>
    </div>
    <div className="master-detail">
      <div className="list-pane">
        <DataTable rows={rows} columns={listColumns} onRowClick={r => setNo(r.refno)} />
      </div>
      {no && <div className="detail-pane">
        <div className="detail-title"><h3>Reference order {no}</h3>
          <span><button onClick={() => printTarget('detail')}>Print</button>
          <button onClick={() => setNo(null)}>Close</button></span></div>
        <OrderDetail no={no} />
      </div>}
    </div>
  </div>
}

function SimpleList({ title, endpoint, kind, columns, fields }: {
  title: string; endpoint: string; kind: string; columns: Column[]; fields: { key: string; label: string }[]
}) {
  const [rows, setRows] = useState<Row[]>([])
  const load = (f: Row = {}) => api(endpoint + '?' + new URLSearchParams(f)).then(setRows)
  useEffect(() => { load() }, [])
  return <div><h2>{title}</h2>
    <div className="search-row">
      <Filters fields={fields} onChange={load} />
      <div className="toolbar"><button onClick={() => load()}>Find</button>
        <button onClick={() => downloadCsv(`${kind}.csv`, rows, columns)}>CSV</button><button onClick={() => printTarget('list')}>Print</button></div>
    </div>
    <DataTable rows={rows} columns={columns} />
  </div>
}

function Analysis() {
  const [rows, setRows] = useState<Row[]>([])
  const [filter, setFilter] = useState<Row>({})
  const [mode, setMode] = useState<'all' | 'active' | 'inactive'>('active')
  useEffect(() => { api<Row[]>('/analysis/customers').then(setRows) }, [])
  const customerRows = rows.filter(r => r.key !== '** ALL **' &&
    (!filter.code || String(r.key).toLowerCase().startsWith(String(filter.code).toLowerCase())) &&
    (!filter.name || String(r.name).toLowerCase().includes(String(filter.name).toLowerCase())))
  const visibleCustomerRows = customerRows.filter(r => {
    const last = Number(r.last_year) || 0
    const current = Number(r.ytd_ord) || 0
    if (mode === 'active') return last > 0 || current > 0
    if (mode === 'inactive') return last === 0 && current === 0
    return true
  })
  const sum = (key: string) => visibleCustomerRows.reduce((a, r) => a + (Number(r[key]) || 0), 0)
  const footerRow = mode !== 'all'
    ? { key: '** ALL **', last_year: sum('last_year'), this_year: sum('this_year'),
        ytd_ord: sum('ytd_ord'), ytd_shp: sum('ytd_shp') }
    : rows.find(r => r.key === '** ALL **')
  const labels = customerRows[0] || {}
  const customerColumns: Column[] = [
    { key: 'key', title: 'Customer', width: '110px' }, { key: 'name', title: 'Name', width: '260px' },
    { key: 'prodline', title: 'Line', width: '60px' },
    { key: 'last_year', title: labels.last_label || 'Last', width: '100px', align: 'right' },
    { key: 'this_year', title: labels.this_label || 'This', width: '100px', align: 'right' },
    { key: 'ytd_ord', title: `Ord ${labels.db_year || ''}`, width: '100px', align: 'right' },
    { key: 'ytd_shp', title: `Shp ${labels.db_year || ''}`, width: '100px', align: 'right' }]
  return <div className="page-full"><h2>Order analysis</h2>
    <div className="search-row">
      <Filters fields={[{ key: 'code', label: 'Customer code' }, { key: 'name', label: 'Customer name' }]} onChange={setFilter} />
      <div className="toolbar"><button onClick={() => setFilter({ ...filter })}>Find</button>
        <button onClick={() => downloadCsv('order-analysis.csv', visibleCustomerRows, customerColumns)}>CSV</button><button onClick={() => printTarget('list')}>Print</button></div>
    </div>
    <div className="summary-bar">
      <span>Customers: <b>{customerRows.length}</b> (showing <b>{visibleCustomerRows.length}</b>)</span>
      <span>Last year active: <b>{customerRows.filter(r => (Number(r.last_year) || 0) > 0).length}</b></span>
      <span>Current year active: <b>{customerRows.filter(r => (Number(r.ytd_ord) || 0) > 0).length}</b></span>
      <ActiveToggles
        activeChecked={mode !== 'inactive'} inactiveChecked={mode !== 'active'}
        activeLabel="Active" inactiveLabel="Not active"
        activeCount={customerRows.filter(r => (Number(r.last_year) || 0) > 0 || (Number(r.ytd_ord) || 0) > 0).length}
        inactiveCount={customerRows.filter(r => (Number(r.last_year) || 0) === 0 && (Number(r.ytd_ord) || 0) === 0).length}
        onChange={v => setMode(v.active && v.inactive ? 'all' : v.active ? 'active' : 'inactive')} />
    </div>
    <div className="list-pane with-footer">
      <DataTable rows={visibleCustomerRows} columns={customerColumns} />
      {footerRow && <div className="table-footer"><table>
        <colgroup>{customerColumns.map(c => <col key={c.key} style={{ width: c.width }} />)}</colgroup>
        <tbody><tr>{customerColumns.map(c => (
          <td key={c.key} style={{ textAlign: c.align || 'left' }}>
            {c.align === 'right' ? money(Number(footerRow[c.key]) || 0) : (footerRow[c.key] ?? '')}
          </td>
        ))}</tr></tbody>
      </table></div>}
    </div>
  </div>
}

function OrderItemSummary() {
  const [rows, setRows] = useState<Row[]>([])
  const [sel, setSel] = useState<Row | null>(null)
  const [items, setItems] = useState<Row[]>([])
  const [itemFilter, setItemFilter] = useState<Row>({ code: '', descrip: '' })
  const [mode, setMode] = useState<'all' | 'active' | 'inactive'>('active')
  const [msg, setMsg] = useState('')
  const load = (f: Row = {}) => api<Row[]>('/analysis/customers').then(all => {
    const code = (f.code || '').toLowerCase()
    const name = (f.name || '').toLowerCase()
    setRows(all.filter(r => r.key !== '** ALL **' &&
      (!code || String(r.key).toLowerCase().startsWith(code)) &&
      (!name || String(r.name).toLowerCase().includes(name))))
  }).catch(e => setMsg(String(e)))
  useEffect(() => { load() }, [])
  const visibleRows = rows.filter(r => {
    const last = Number(r.last_year) || 0
    const current = Number(r.ytd_ord) || 0
    if (mode === 'active') return last > 0 || current > 0
    if (mode === 'inactive') return last === 0 && current === 0
    return true
  })
  const changeMode = (m: 'all' | 'active' | 'inactive') => {
    setMode(m)
    if (sel && !rows.some(r => r.key === sel.key &&
      (m === 'all' || (m === 'active'
        ? (Number(r.last_year) || 0) > 0 || (Number(r.ytd_ord) || 0) > 0
        : (Number(r.last_year) || 0) === 0 && (Number(r.ytd_ord) || 0) === 0)))) setSel(null)
  }
  const open = (r: Row) => {
    setSel(r)
    setItemFilter({ code: '', descrip: '' })
    api<Row[]>('/analysis/items?customer=' + encodeURIComponent(r.key))
      .then(res => { setItems(res); setMsg('') }).catch(e => setMsg(String(e)))
  }
  const visibleItems = items.filter(r =>
    (!itemFilter.code || String(r.key).toLowerCase().startsWith(String(itemFilter.code).toLowerCase())) &&
    (!itemFilter.descrip || String(r.name).toLowerCase().includes(String(itemFilter.descrip).toLowerCase())))
  const customerColumns: Column[] = [
    { key: 'key', title: 'Customer code', width: '130px' },
    { key: 'name', title: 'Name', width: '320px' },
    { key: 'ytd_ord', title: `Ord ${rows[0]?.db_year || ''}`, width: '140px', align: 'right' }]
  const itemColumns: Column[] = [
    { key: 'catpage', title: 'Cat page', width: '80px' },
    { key: 'key', title: 'Item', width: '100px' }, { key: 'name', title: 'Description', width: '240px' },
    { key: 'last_mtd_ord', title: 'Ord', width: '90px', align: 'right', format: 'int', group: sel?.last_label || 'Last' },
    { key: 'last_mtd_shp', title: 'Shp', width: '90px', align: 'right', format: 'int', group: sel?.last_label || 'Last' },
    { key: 'last_eoy_ord', title: 'Ord', width: '90px', align: 'right', format: 'int', group: sel?.eoy_label || 'EOY' },
    { key: 'last_eoy_shp', title: 'Shp', width: '90px', align: 'right', format: 'int', group: sel?.eoy_label || 'EOY' },
    { key: 'cur_mtd_ord', title: 'Ord', width: '90px', align: 'right', format: 'int', group: String(sel?.db_year || 'Current') },
    { key: 'cur_mtd_shp', title: 'Shp', width: '90px', align: 'right', format: 'int', group: String(sel?.db_year || 'Current') }]
  return <div className="page-full"><h2>Item analysis</h2>
    <div className="search-row">
      <Filters fields={[{ key: 'code', label: 'Customer code' }, { key: 'name', label: 'Customer name' }]} onChange={load} />
      <div className="toolbar"><button onClick={() => load()}>Find</button>
        <button onClick={() => downloadCsv('item-analysis-customers.csv', visibleRows, customerColumns)}>CSV</button><button onClick={() => printTarget('list')}>Print</button></div>
    </div>
    <div className="summary-bar">
      <span>Customers: <b>{rows.length}</b> (showing <b>{visibleRows.length}</b>)</span>
      <span>Last year active: <b>{rows.filter(r => (Number(r.last_year) || 0) > 0).length}</b></span>
      <span>Current year active: <b>{rows.filter(r => (Number(r.ytd_ord) || 0) > 0).length}</b></span>
      <ActiveToggles
        activeChecked={mode !== 'inactive'} inactiveChecked={mode !== 'active'}
        activeLabel="Active" inactiveLabel="Not active"
        activeCount={rows.filter(r => (Number(r.last_year) || 0) > 0 || (Number(r.ytd_ord) || 0) > 0).length}
        inactiveCount={rows.filter(r => (Number(r.last_year) || 0) === 0 && (Number(r.ytd_ord) || 0) === 0).length}
        onChange={v => changeMode(v.active && v.inactive ? 'all' : v.active ? 'active' : 'inactive')} />
    </div>
    <div className="master-detail">
      <div className="list-pane">
        <DataTable rows={visibleRows} columns={customerColumns} onRowClick={open} empty="No customers." />
      </div>
      {sel && <div className="detail-pane wide fill-detail">
        <div className="detail-title"><h3>{sel.key} {sel.name}</h3>
          <span>
            <button onClick={() => downloadCsv(`item-analysis-${sel.key}.csv`, visibleItems,
              itemColumns.map(c => ({ key: c.key, title: c.group ? `${c.group} ${c.title}` : c.title })))}>CSV</button>
            <button onClick={() => printTarget('detail')}>Print</button>
            <button onClick={() => setSel(null)}>Close</button>
          </span></div>
        <div className="toolbar detail-filter-toolbar">
          <label className="field"><span>Item code</span><input value={itemFilter.code}
            onChange={e => setItemFilter({ ...itemFilter, code: e.target.value })} /></label>
          <label className="field"><span>Description</span><input value={itemFilter.descrip}
            onChange={e => setItemFilter({ ...itemFilter, descrip: e.target.value })} /></label>
          <span>{visibleItems.length} items</span>
        </div>
        <DataTable rows={visibleItems} columns={itemColumns} empty="No items for this customer." />
      </div>}
    </div>
    {msg && <div className="msg">{msg}</div>}
  </div>
}

function Aging() {
  const [rows, setRows] = useState<Row[]>([])
  const [sel, setSel] = useState<Row | null>(null)
  const [report, setReport] = useState<any>(null)
  const [mode, setMode] = useState<'all' | 'with' | 'without'>('with')
  const [msg, setMsg] = useState('')
  const load = (f: Row = {}) => api<Row[]>('/ar/customers').then(all => {
    const code = (f.code || '').toLowerCase()
    const name = (f.name || '').toLowerCase()
    setRows(all.filter(r => (!code || String(r.cust).toLowerCase().startsWith(code)) &&
      (!name || String(r.name).toLowerCase().includes(name))))
  }).catch(e => setMsg(String(e)))
  const withAr = rows.filter(r => (Number(r.balance) || 0) !== 0)
  const visibleRows = rows.filter(r => {
    const has = (Number(r.balance) || 0) !== 0
    return mode === 'all' || (mode === 'with' ? has : !has)
  })
  useEffect(() => { load() }, [])
  const open = (r: Row) => {
    setSel(r); setReport(null)
    api('/ar/aging?customer=' + encodeURIComponent(r.cust))
      .then(res => { setReport(res); setMsg('') }).catch(e => setMsg(String(e)))
  }
  const customerColumns: Column[] = [
    { key: 'cust', title: 'Customer code', width: '120px' },
    { key: 'name', title: 'Name', width: '320px' },
    { key: 'balance', title: 'A/R balance', width: '140px', align: 'right' }]
  const agingColumns: Column[] = [
    { key: 'inv1', title: 'Invoice', width: '110px' }, { key: 'invdate', title: 'Inv date', width: '110px' },
    { key: 'duedate', title: 'Due date', width: '110px' },
    { key: 'current', title: 'Current', align: 'right', width: '100px' },
    { key: 'days1_30', title: '1-30', align: 'right', width: '100px' },
    { key: 'days31_60', title: '31-60', align: 'right', width: '100px' },
    { key: 'days61', title: '61+', align: 'right', width: '100px' },
    { key: 'payment', title: 'Payment', align: 'right', width: '100px' },
    { key: 'remark', title: 'Remark' }]
  return <div className="page-full"><h2>A/R aging</h2>
    <div className="search-row">
      <Filters fields={[{ key: 'code', label: 'Customer code' }, { key: 'name', label: 'Customer name' }]} onChange={load} />
      <div className="toolbar"><button onClick={() => load()}>Find</button>
        <button onClick={() => downloadCsv('ar-aging-customers.csv', visibleRows, customerColumns)}>CSV</button><button onClick={() => printTarget('list')}>Print</button></div>
    </div>
    <div className="summary-bar">
      <span>Customers: <b>{rows.length}</b> (showing <b>{visibleRows.length}</b>)</span>
      <ActiveToggles
        activeChecked={mode !== 'without'} inactiveChecked={mode !== 'with'}
        activeLabel="With A/R" inactiveLabel="No A/R"
        activeCount={withAr.length} inactiveCount={rows.length - withAr.length}
        onChange={v => setMode(v.active && v.inactive ? 'all' : v.active ? 'with' : 'without')} />
    </div>
    <div className="master-detail">
      <div className="list-pane">
        <DataTable rows={visibleRows} columns={customerColumns} onRowClick={open} />
      </div>
      {sel && <div className="detail-pane wide">
        <div className="detail-title"><h3>{sel.cust} {sel.name}</h3>
          <span>
            <button onClick={() => downloadCsv(`ar-aging-${sel.cust}.csv`, report?.lines || [], agingColumns)}>CSV</button>
            <button onClick={() => printTarget('detail')}>Print</button>
            <button onClick={() => { setSel(null); setReport(null) }}>Close</button>
          </span></div>
        {report ? <>
          <DataTable rows={report.lines || []} columns={agingColumns} />
          <div className="totals">
            <div>Balance forward: <b>{money(report.balance_forward)}</b></div>
            <div>Current: <b>{money(report.current)}</b></div>
            <div>1-30: <b>{money(report.days1_30)}</b></div>
            <div>31-60: <b>{money(report.days31_60)}</b></div>
            <div>61+: <b>{money(report.days61)}</b></div>
            <div>Payments: <b>{money(report.payments)}</b></div>
            <div>Net A/R: <b>{money(report.net_ar)}</b></div>
          </div>
          {report.cheques?.length > 0 && <div><h4>Post-dated cheques</h4>
            <DataTable rows={report.cheques} columns={[
              { key: 'chqno', title: 'Cheque no', width: '120px' },
              { key: 'chqdate', title: 'Date', width: '120px' },
              { key: 'chqamt', title: 'Amount', align: 'right' }]} /></div>}
          {report.comments?.length > 0 && <div className="comments"><h4>Comments</h4>
            {report.comments.map((c: string, i: number) => <div key={i}>{c}</div>)}</div>}
        </> : <div className="msg">Loading…</div>}
      </div>}
    </div>
    {msg && <div className="msg">{msg}</div>}
  </div>
}

function History() {
  const [rows, setRows] = useState<Row[]>([])
  const [sel, setSel] = useState<Row | null>(null)
  const [history, setHistory] = useState<Row[]>([])
  const [from, setFrom] = useState(sixMonthsAgo)
  const [mode, setMode] = useState<'all' | 'with' | 'without'>('with')
  const [kind, setKind] = useState<'both' | 'invoice' | 'payment'>('both')
  const [msg, setMsg] = useState('')
  const load = (f: Row = {}) => api<Row[]>('/ar/customers').then(all => {
    const code = (f.code || '').toLowerCase()
    const name = (f.name || '').toLowerCase()
    setRows(all.filter(r => (!code || String(r.cust).toLowerCase().startsWith(code)) &&
      (!name || String(r.name).toLowerCase().includes(name))))
  }).catch(e => setMsg(String(e)))
  useEffect(() => { load() }, [])
  const loadHistory = (cust: string, fromDate: string) =>
    api<Row[]>('/ar/history?customer=' + encodeURIComponent(cust) + '&from=' + encodeURIComponent(fromDate))
      .then(res => { setHistory(res); setMsg('') }).catch(e => setMsg(String(e)))
  const withAr = rows.filter(r => (Number(r.balance) || 0) !== 0)
  const visibleRows = rows.filter(r => {
    const has = (Number(r.balance) || 0) !== 0
    return mode === 'all' || (mode === 'with' ? has : !has)
  })
  const open = (r: Row) => { setSel(r); setHistory([]); loadHistory(r.cust, from) }
  const onSearch = (f: Row) => {
    load(f)
    if (sel) loadHistory(sel.cust, from)
  }
  const changeFrom = (d: string) => {
    setFrom(d)
    if (sel) loadHistory(sel.cust, d)
  }
  const visibleHistory = history.filter(h => kind === 'both' || h.kind === kind)
  const customerColumns: Column[] = [
    { key: 'cust', title: 'Customer code', width: '120px' },
    { key: 'name', title: 'Name', width: '320px' },
    { key: 'balance', title: 'A/R balance', width: '140px', align: 'right' }]
  const historyColumns: Column[] = [
    { key: 'trndate', title: 'Date', width: '110px' }, { key: 'invnos', title: 'Invoice', width: '140px' },
    { key: 'duedate', title: 'Due date', width: '110px' },
    { key: 'amt1', title: 'Invoice amt', align: 'right', width: '110px' },
    { key: 'amt2', title: 'Payment', align: 'right', width: '110px' },
    { key: 'remark', title: 'Remark' }]
  return <div className="page-full"><h2>A/R history</h2>
    <div className="search-row">
      <Filters fields={[{ key: 'code', label: 'Customer code' }, { key: 'name', label: 'Customer name' }]}
        onChange={onSearch} />
      <div className="toolbar"><button onClick={() => { if (sel) loadHistory(sel.cust, from); else load() }}>Find</button>
        <button onClick={() => downloadCsv('ar-history-customers.csv', visibleRows, customerColumns)}>CSV</button><button onClick={() => printTarget('list')}>Print</button></div>
    </div>
    <div className="summary-bar">
      <span>Customers: <b>{rows.length}</b> (showing <b>{visibleRows.length}</b>)</span>
      <ActiveToggles
        activeChecked={mode !== 'without'} inactiveChecked={mode !== 'with'}
        activeLabel="With A/R" inactiveLabel="No A/R"
        activeCount={withAr.length} inactiveCount={rows.length - withAr.length}
        onChange={v => setMode(v.active && v.inactive ? 'all' : v.active ? 'with' : 'without')} />
    </div>
    <div className="master-detail">
      <div className="list-pane">
        <DataTable rows={visibleRows} columns={customerColumns} onRowClick={open} />
      </div>
      {sel && <div className="detail-pane wide fill-detail">
        <div className="detail-title"><h3>{sel.cust} {sel.name}</h3>
          <span>
            <button onClick={() => downloadCsv(`ar-history-${sel.cust}.csv`, visibleHistory, historyColumns)}>CSV</button>
            <button onClick={() => printTarget('detail')}>Print</button>
            <button onClick={() => setSel(null)}>Close</button>
          </span></div>
        <div className="toolbar history-toolbar">
          <label className="field"><span>From date</span><input type="date" value={from}
            onChange={e => changeFrom(e.target.value)} /></label>
          <ActiveToggles
            activeChecked={kind !== 'payment'} inactiveChecked={kind !== 'invoice'}
            activeLabel="Invoices" inactiveLabel="Payments"
            activeCount={history.filter(h => h.kind === 'invoice').length}
            inactiveCount={history.filter(h => h.kind === 'payment').length}
            onChange={v => setKind(v.active && v.inactive ? 'both' : v.active ? 'invoice' : 'payment')} />
        </div>
        <DataTable rows={visibleHistory} columns={historyColumns} />
      </div>}
    </div>
    {msg && <div className="msg">{msg}</div>}
  </div>
}

function SalesOrders() {
  const [rows, setRows] = useState<Row[]>([])
  const [sel, setSel] = useState<Row | null>(null)
  const [doc, setDoc] = useState<any>(null)
  const [name, setName] = useState('')
  const [msg, setMsg] = useState('')
  const list = () => api<Row[]>('/sales-orders').then(setRows).catch(e => setMsg(String(e)))
  useEffect(() => { list() }, [])
  const open = (r: Row) => api<any>('/sales-orders/' + r.id)
    .then(d => { setSel(r); setName(d.name); setDoc(d.doc); setMsg('') })
    .catch(e => setMsg(String(e)))
  const create = async () => {
    try {
      const created: any = await api('/sales-orders', {
        method: 'POST', body: JSON.stringify({ name: 'New sales order' }),
      })
      await list()
      setSel({ id: created.id, name: 'New sales order' })
      setName('New sales order')
      setDoc((await api<any>('/sales-orders/' + created.id)).doc)
    } catch (e) { setMsg(String(e)) }
  }
  const save = async () => {
    if (!sel) return
    try {
      await api('/sales-orders/' + sel.id, { method: 'PUT', body: JSON.stringify({ name, doc }) })
      setMsg('Saved'); list()
    } catch (e) { setMsg(String(e)) }
  }
  const del = async () => {
    if (!sel || !confirm(`Delete sales order "${name}"?`)) return
    await api('/sales-orders/' + sel.id, { method: 'DELETE' })
    setSel(null); setDoc(null); list()
  }
  const setHeader = (k: string, v: string) => setDoc({ ...doc, hdr: { ...doc.hdr, [k]: v } })
  const setItem = (i: number, patch: Row) => {
    const items = [...(doc.itm || [])]
    items[i] = { ...items[i], ...patch }
    setDoc({ ...doc, itm: items })
  }
  return <div className="page-full"><h2>Sales orders</h2>
    <div className="toolbar"><button onClick={create}>New sales order</button></div>
    <div className="master-detail">
      <div className="list-pane">
        <DataTable rows={rows} columns={[
          { key: 'name', title: 'Name', width: '200px' }, { key: 'cust', title: 'Customer', width: '100px' },
          { key: 'cname', title: 'Name', width: '220px' }, { key: 'items', title: 'Items', width: '70px', align: 'right', format: 'int' },
          { key: 'updated_at', title: 'Updated', width: '150px' }]}
          onRowClick={open} empty="No sales orders yet — create one with 'New sales order'." />
      </div>
      {sel && doc && <div className="detail-pane wide">
        <div className="detail-title"><h3>{name}</h3>
          <button onClick={() => setSel(null)}>Close</button></div>
        <label className="field"><span>Name</span><input value={name} onChange={e => setName(e.target.value)} /></label>
        <div className="grid">
          <Field label="Order no" value={doc.hdr?.SONO} onChange={v => setHeader('SONO', v)} />
          <Field label="Order date" value={doc.hdr?.SODATE} onChange={v => setHeader('SODATE', v)} />
          <Field label="Customer" value={doc.hdr?.CUST} onChange={v => setHeader('CUST', v)} />
          <Field label="Name" value={doc.hdr?.CNAME} onChange={v => setHeader('CNAME', v)} />
          <Field label="Cust order no" value={doc.hdr?.CORDNO} onChange={v => setHeader('CORDNO', v)} />
          <Field label="Ship date" value={doc.hdr?.CSHIP} onChange={v => setHeader('CSHIP', v)} />
          <Field label="FOB" value={doc.hdr?.CFOB} onChange={v => setHeader('CFOB', v)} />
        </div>
        <label className="field"><span>Remark</span><textarea value={doc.hdr?.REMARK || ''}
          onChange={e => setHeader('REMARK', e.target.value)} /></label>
        <h4>Items</h4>
        <div className="table-wrap"><table><thead><tr><th>Item</th><th>Description</th><th>Qty</th><th>Price</th><th>Vol disc</th><th>Sub</th><th></th></tr></thead>
          <tbody>{(doc.itm || []).map((l: any, i: number) => <tr key={i}>
            <td><input value={l.ITEM} onChange={e => setItem(i, { ITEM: e.target.value })} /></td>
            <td><input value={l.DESCRIP} onChange={e => setItem(i, { DESCRIP: e.target.value })} /></td>
            <td><input type="number" value={l.ORDQTY} onChange={e => setItem(i, { ORDQTY: +e.target.value })} /></td>
            <td><input type="number" step="0.01" value={l.PRICE} onChange={e => setItem(i, { PRICE: +e.target.value })} /></td>
            <td><input type="number" step="0.01" value={l.VOLDISC} onChange={e => setItem(i, { VOLDISC: +e.target.value })} /></td>
            <td>{money(l.SUB)}</td>
            <td><button onClick={() => setDoc({ ...doc, itm: doc.itm.filter((_: any, j: number) => j !== i) })}>×</button></td>
          </tr>)}</tbody></table></div>
        <div className="toolbar">
          <button onClick={() => setDoc({ ...doc, itm: [...(doc.itm || []), { ITEM: '', DESCRIP: '', REMARK: '', ORDQTY: 0, PRICE: 0, VOLDISC: 0, SUB: 0 }] })}>Add item</button>
          <button onClick={save}>Save</button>
          <a href={`/api/sales-orders/${sel.id}/export`} download>Export JSON</a>
          <button onClick={del}>Delete</button>
        </div>
      </div>}
    </div>
    {msg && <div className="msg">{msg}</div>}
  </div>
}

function OpenDbDialog({ onOpen, onClose }: { onOpen: (p: string) => void; onClose: () => void }) {
  const [view, setView] = useState<any>(null)
  const [path, setPath] = useState('')
  const [recent, setRecent] = useState<string[]>([])
  const [msg, setMsg] = useState('')
  const browse = (p = '') => api<any>('/files/browse?path=' + encodeURIComponent(p))
    .then(v => { setView(v); setPath(v.path); setMsg(''); return true })
    .catch(e => { setMsg(String(e)); return false })
  useEffect(() => {
    api<any>('/db/recent').then(async d => {
      setRecent(d.recent || [])
      const ok = await browse(d.folder || '')
      if (!ok && d.folder) browse('')
    }).catch(() => browse())
  }, [])
  return <div className="modal-backdrop" onMouseDown={e => { if (e.target === e.currentTarget) onClose() }}>
    <div className="modal">
      <h3>Open database</h3>
      {recent.length > 0 && <div className="recent">
        <div className="recent-title">Recent databases</div>
        {recent.map(p => <button key={p} className="recent-item"
          onClick={() => onOpen(p)}>{p}</button>)}
      </div>}
      <div className="pathbar">
        <input value={path} onChange={e => setPath(e.target.value)}
          onKeyDown={e => e.key === 'Enter' && browse(path)} />
        <button onClick={() => browse(path)}>Go</button>
        {view?.parent && view.parent !== view.path && <button onClick={() => browse(view.parent)}>↑ Up</button>}
      </div>
      {view?.roots?.length > 0 && <div className="roots">
        {view.roots.map((r: any) => <button key={r.path} onClick={() => browse(r.path)}>{r.name}</button>)}
        <button onClick={() => browse(view.home)}>Home</button>
      </div>}
      {msg && <div className="msg">{msg}</div>}
      <div className="filelist">
        {(view?.entries || []).map((e: any) => <button key={e.path}
          className="fileitem" onClick={() => e.dir ? browse(e.path) : onOpen(e.path)}>
          <span>{e.dir ? '📁' : '🗄'}</span><span>{e.name}</span>
          {!e.dir && <span className="size">{(e.size / 1024).toFixed(0)} KB</span>}
        </button>)}
      </div>
      <div className="toolbar"><button onClick={onClose}>Cancel</button></div>
    </div>
  </div>
}

export default function App() {
  const [page, setPage] = useState('customers')
  const [status, setStatus] = useState<any>(null)
  const [path, setPath] = useState('')
  const [dialog, setDialog] = useState(false)
  const [msg, setMsg] = useState('')
  const [checking, setChecking] = useState(false)
  const refresh = () => api('/status').then(setStatus).catch(() => setStatus(null))
  useEffect(() => {
    refresh()
    const t = setTimeout(refresh, 3000)
    return () => clearTimeout(t)
  }, [])
  const checkUpdates = async () => {
    setChecking(true)
    try { await api('/update/check', { method: 'POST' }); await refresh() }
    catch (e) { setMsg(String(e)) }
    setChecking(false)
  }
  const installUpdate = async () => {
    if (!confirm('Install the update and restart PEL?')) return
    try {
      await api('/update/install', { method: 'POST' })
      setMsg('Installing update — the program will restart shortly.')
      setTimeout(() => window.location.reload(), 4000)
    } catch (e) { setMsg(String(e)) }
  }
  const open = async (target?: string) => {
    const p = target ?? path
    try { await api('/db/open', { method: 'POST', body: JSON.stringify({ path: p }) }); setMsg(''); window.location.reload() }
    catch (e) { setMsg(String(e)) }
  }
  const close = async () => { await api('/db/close', { method: 'POST' }); window.location.reload() }
  const menu: { group: string; items: { id: string; label: string }[] }[] = [
    { group: 'View', items: [{ id: 'customers', label: 'Customers' }, { id: 'items', label: 'Items' }, { id: 'orders', label: 'Orders' }] },
    { group: 'List', items: [{ id: 'order-items', label: 'Order items' }, { id: 'back-orders', label: 'Back orders' }] },
    { group: 'Report', items: [{ id: 'analysis', label: 'Order analysis' }, { id: 'item-analysis', label: 'Item analysis' }, { id: 'aging', label: 'A/R aging' }, { id: 'history', label: 'A/R history' }] },
    // { group: 'Sales', items: [{ id: 'sales', label: 'Sales orders (JSON)' }] },
  ]
  return <div className="app">
    <header>
      <b>PEL Offline Browser</b>
      <span className="dbinfo">{status?.open ? `Database: ${status.database.path} — data as of ${status.database?.meta?.db_date || ''}` : 'No database opened'}</span>
      {status?.update && <span className="update-banner">Update {status.update.version} available
        <button onClick={installUpdate}>Install</button></span>}
      {status?.database?.meta?.has_last_year_orders === false &&
        <span className="notice-banner">No last-year orders found - this database may be an older version</span>}
      {status?.database?.meta?.old_database &&
        <span className="notice-banner old-db">Old database ({status.database.meta.db_date}) - reports may be incomplete</span>}
      <button onClick={() => setDialog(true)}>Open database…</button>
      <button onClick={checkUpdates} disabled={checking}>{checking ? 'Checking…' : 'Check updates'}</button>
      <button onClick={close}>Close</button>
    </header>
    <aside>
      {menu.map(g => <div key={g.group} className="menu-group">
        <div className="menu-title">{g.group}</div>
        {g.items.map(i => <button key={i.id} className={page === i.id ? 'active' : ''}
          onClick={() => setPage(i.id)}>{i.label}</button>)}
      </div>)}
      <div className="menu-footer">PEL {status?.version || ''}</div>
    </aside>
    <main>
      {msg && <div className="msg">{msg}</div>}
      {page === 'customers' && <Customers />}
      {page === 'items' && <Items />}
      {page === 'orders' && <Orders year={new Date().getFullYear()} />}
      {page === 'order-items' && <OrderItems />}
      {page === 'back-orders' && <BackOrders />}
      {page === 'analysis' && <Analysis />}
      {page === 'item-analysis' && <OrderItemSummary />}
      {page === 'aging' && <Aging />}
      {page === 'history' && <History />}
      {page === 'sales' && <SalesOrders />}
    </main>
    {dialog && <OpenDbDialog onClose={() => setDialog(false)}
      onOpen={p => { setPath(p); setDialog(false); open(p) }} />}
  </div>
}
