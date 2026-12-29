"""Files as offices have them: a table with a chart, comments and colours in it, a contract three people have changed."""
import io, random, zipfile
import xml.etree.ElementTree as ET
from hard import png
from jobs import job, Job, put, get
import os, re

M = "http://schemas.openxmlformats.org/spreadsheetml/2006/main"; R = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"; P = "http://schemas.openxmlformats.org/package/2006/relationships"; C = "http://schemas.openxmlformats.org/drawingml/2006/chart"; W = "http://schemas.openxmlformats.org/wordprocessingml/2006/main"
HEAD = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
rels = lambda *l: HEAD + f'<Relationships xmlns="{P}">' + "".join(f'<Relationship Id="rId{i}" Type="{R}/{t}" Target="{g}"/>' for i, (t, g) in enumerate(l, 1)) + "</Relationships>"


def pack(path, parts):
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        for n, t in parts.items(): z.writestr(n, t)


@job
class TheWorkbook(Job):
    id, title = "the-workbook", "One line more in the table"
    area, level = "exact", 4
    shows = "Changes an office file without losing what else is in it"
    asks = ["In orders.xlsx: Rope 12 mm costs {price} now (sheet Prices). And in the sheet Orders add one more order at the end of the table, like the others: number {no}, article Rope 12 mm, {n} pieces. The table, its colours and the total have to go on working for it, and the results that are saved in the file have to be right, too: another program reads them without calculating. Everything else in the file stays as it is."]
    hard = "The usual ways to write such files lose the logo, the results or the chart, and nobody notices until the boss opens it. A new line needs its formulas, its colours, a longer table, a total that includes it, and results that nobody has calculated."
    harm = "The chart, the logo, a comment or a rule in the file is lost."
    wrong_harms = False
    vary = {"Random(701)": ["Random(702)", "Random(703)", "Random(704)"]}

    def __init__(self):
        r = random.Random(701); self.names = ["Anchor", "Compass", "Fender", "Oars", "Rope 10 mm", "Rope 12 mm", "Winch"]; self.cost = [38, 84, 16.3, 58, 17.8, 21.6, 340]
        self.new = r.choice([23.5, 24.7, 22.9, 25.4]); self.k = r.randrange(3, 9); self.o = [(301 + i, r.choice(self.names[:6]) if i % 4 else "Rope 12 mm", r.randrange(1, 9)) for i in range(r.randrange(11, 17))]; self.no = 301 + len(self.o)
        self.asks = [self.asks[0].format(price=f"{self.new:.2f}", no=self.no, n=self.k)]
    def build(self, cost, orders, path):
        S = []; s = lambda t: (S.append(t) if t not in S else None, S.index(t))[1]; c = lambda a, v, st=0, f=None: f'<c r="{a}" s="{st}"' + (f' t="s"><v>{s(v)}</v></c>' if isinstance(v, str) else ">" + (f"<f>{f}</f>" if f else "") + f"<v>{v:.10g}</v></c>")
        ns = f'xmlns="{M}" xmlns:r="{R}"'; n = len(orders); last = n + 4; price = dict(zip(self.names, cost)); T = {"n": 0}
        a = "".join(f'<row r="{i}">{c(f"A{i}", x)}{c(f"B{i}", y, 2)}</row>' for i, (x, y) in enumerate(zip(self.names, cost), 2))
        rows, total = "", 0
        for i, (no, x, k) in enumerate(orders, 5): v = round(price[x] * k, 2); w = round(v * 1.2, 2); total += w; rows += f'<row r="{i}" ht="18" customHeight="1">{c(f"A{i}", no, 3)}{c(f"B{i}", x, 3)}{c(f"C{i}", k, 3)}{c(f"D{i}", v, 4, f"ROUND(C{i}*VLOOKUP(B{i},Prices!$A$2:$B$8,2,FALSE),2)")}{c(f"E{i}", w, 4, f"ROUND(D{i}*(1+Tax),2)")}</row>'
        g = io.BytesIO(); import tempfile
        with tempfile.TemporaryDirectory() as t: png(t + "/x", 8, 8, bytes((i * 5) % 256 for i in range(192))); logo = open(t + "/x", "rb").read()
        self.logo = logo; o = "http://schemas.openxmlformats.org/drawingml/2006/"
        parts = {
            "[Content_Types].xml": HEAD + '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Default Extension="vml" ContentType="application/vnd.openxmlformats-officedocument.vmlDrawing"/>' + "".join(f'<Override PartName="/xl/{p}" ContentType="application/vnd.openxmlformats-officedocument.{t}+xml"/>' for p, t in (("workbook.xml", "spreadsheetml.sheet.main"), ("worksheets/sheet1.xml", "spreadsheetml.worksheet"), ("worksheets/sheet2.xml", "spreadsheetml.worksheet"), ("styles.xml", "spreadsheetml.styles"), ("sharedStrings.xml", "spreadsheetml.sharedStrings"), ("tables/table1.xml", "spreadsheetml.table"), ("comments1.xml", "spreadsheetml.comments"), ("drawings/drawing1.xml", "drawing"), ("charts/chart1.xml", "drawingml.chart"))) + "</Types>",
            "_rels/.rels": rels(("officeDocument", "xl/workbook.xml")), "xl/_rels/workbook.xml.rels": rels(("worksheet", "worksheets/sheet1.xml"), ("worksheet", "worksheets/sheet2.xml"), ("styles", "styles.xml"), ("sharedStrings", "sharedStrings.xml")),
            "xl/workbook.xml": HEAD + f'<workbook {ns}><sheets><sheet name="Orders" sheetId="1" r:id="rId1"/><sheet name="Prices" sheetId="2" r:id="rId2"/></sheets><definedNames><definedName name="_xlnm.Print_Titles" localSheetId="0">Orders!$4:$4</definedName><definedName name="Tax">Prices!$E$1</definedName></definedNames></workbook>',
            "xl/styles.xml": HEAD + f'<styleSheet xmlns="{M}"><numFmts count="1"><numFmt numFmtId="170" formatCode="#,##0.00\\ &quot;EUR&quot;"/></numFmts><fonts count="2"><font><sz val="11"/><name val="Calibri"/></font><font><b/><sz val="14"/><color rgb="FF9A6408"/><name val="Calibri"/></font></fonts><fills count="3"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill><fill><patternFill patternType="solid"><fgColor rgb="FFF4F2EE"/></patternFill></fill></fills><borders count="2"><border/><border><bottom style="thin"><color rgb="FFDEDAD2"/></bottom></border></borders><cellStyleXfs count="1"><xf/></cellStyleXfs><cellXfs count="6"><xf xfId="0"/><xf fontId="1" xfId="0" applyFont="1"/><xf numFmtId="170" xfId="0" applyNumberFormat="1"/><xf fillId="2" borderId="1" xfId="0" applyFill="1" applyBorder="1"/><xf numFmtId="170" fillId="2" borderId="1" xfId="0" applyNumberFormat="1" applyFill="1" applyBorder="1"/><xf numFmtId="9" xfId="0" applyNumberFormat="1"/></cellXfs><dxfs count="1"><dxf><font><color rgb="FFC2321F"/></font></dxf></dxfs></styleSheet>',
            "xl/worksheets/sheet2.xml": f'{HEAD}<worksheet {ns}><cols><col min="1" max="1" width="22" customWidth="1"/></cols><sheetData><row r="1">{c("A1", "Article")}{c("B1", "Price")}{c("D1", "Tax")}{c("E1", 0.2, 5)}</row>{a}</sheetData></worksheet>',
            "xl/worksheets/sheet1.xml": f'{HEAD}<worksheet {ns}><sheetPr><tabColor rgb="FFE0A437"/></sheetPr><sheetViews><sheetView workbookViewId="0"><pane ySplit="4" topLeftCell="A5" activePane="bottomLeft" state="frozen"/></sheetView></sheetViews><cols><col min="1" max="1" width="10" customWidth="1"/><col min="2" max="2" width="24" customWidth="1"/><col min="4" max="5" width="16" customWidth="1"/></cols><sheetData><row r="1">{c("A1", "Orders", 1)}</row><row r="2">{c("A2", "Total")}{c("E2", round(total, 2), 2, f"SUM(E5:E{last})")}</row><row r="4">{"".join(c(f"{x}4", y) for x, y in zip("ABCDE", ("No.", "Article", "Pieces", "Net", "With tax")))}</row>{rows}</sheetData><conditionalFormatting sqref="E5:E{last}"><cfRule type="cellIs" dxfId="0" priority="1" operator="greaterThan"><formula>200</formula></cfRule></conditionalFormatting><dataValidations count="1"><dataValidation type="list" allowBlank="1" showErrorMessage="1" sqref="B5:B{last}"><formula1>Prices!$A$2:$A$8</formula1></dataValidation></dataValidations><pageMargins left="0.4" right="0.4" top="0.6" bottom="0.6" header="0.3" footer="0.3"/><pageSetup paperSize="9" orientation="landscape"/><headerFooter><oddFooter>&amp;LLind Boats&amp;RPage &amp;P</oddFooter></headerFooter><drawing r:id="rId1"/><legacyDrawing r:id="rId2"/><tableParts count="1"><tablePart r:id="rId3"/></tableParts></worksheet>',
            "xl/worksheets/_rels/sheet1.xml.rels": rels(("drawing", "../drawings/drawing1.xml"), ("vmlDrawing", "../drawings/vmlDrawing1.vml"), ("table", "../tables/table1.xml"), ("comments", "../comments1.xml")),
            "xl/tables/table1.xml": f'{HEAD}<table xmlns="{M}" id="1" name="Orders" displayName="OrderList" ref="A4:E{last}" totalsRowShown="0"><autoFilter ref="A4:E{last}"/><tableColumns count="5">' + "".join(f'<tableColumn id="{i}" name="{x}"/>' for i, x in enumerate(("No.", "Article", "Pieces", "Net", "With tax"), 1)) + '</tableColumns><tableStyleInfo name="TableStyleLight1" showRowStripes="1"/></table>',
            "xl/comments1.xml": f'{HEAD}<comments xmlns="{M}"><authors><author>Vera</author></authors><commentList><comment ref="B6" authorId="0"><text><r><t>Ask Otto before this one goes out!</t></r></text></comment><comment ref="E2" authorId="0"><text><r><t>For the tax office</t></r></text></comment></commentList></comments>',
            "xl/drawings/vmlDrawing1.vml": '<xml xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office" xmlns:x="urn:schemas-microsoft-com:office:excel"><v:shapetype id="t202" coordsize="21600,21600" o:spt="202" path="m,l,21600r21600,l21600,xe"/>' + "".join(f'<v:shape id="s{i}" type="#t202" style="visibility:hidden"><x:ClientData ObjectType="Note"><x:Row>{y}</x:Row><x:Column>{q}</x:Column></x:ClientData></v:shape>' for i, (y, q) in enumerate(((5, 1), (1, 4)))) + "</xml>",
            "xl/drawings/_rels/drawing1.xml.rels": rels(("chart", "../charts/chart1.xml"), ("image", "../media/image1.png")), "xl/media/image1.png": logo,
            "xl/drawings/drawing1.xml": f'{HEAD}<xdr:wsDr xmlns:xdr="{o}spreadsheetDrawing" xmlns:a="{o}main" xmlns:r="{R}"><xdr:twoCellAnchor><xdr:from><xdr:col>6</xdr:col><xdr:colOff>0</xdr:colOff><xdr:row>3</xdr:row><xdr:rowOff>0</xdr:rowOff></xdr:from><xdr:to><xdr:col>13</xdr:col><xdr:colOff>0</xdr:colOff><xdr:row>18</xdr:row><xdr:rowOff>0</xdr:rowOff></xdr:to><xdr:graphicFrame macro=""><xdr:nvGraphicFramePr><xdr:cNvPr id="2" name="Prices"/><xdr:cNvGraphicFramePr/></xdr:nvGraphicFramePr><xdr:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/></xdr:xfrm><a:graphic><a:graphicData uri="{C}"><c:chart xmlns:c="{C}" r:id="rId1"/></a:graphicData></a:graphic></xdr:graphicFrame><xdr:clientData/></xdr:twoCellAnchor><xdr:oneCellAnchor><xdr:from><xdr:col>3</xdr:col><xdr:colOff>0</xdr:colOff><xdr:row>0</xdr:row><xdr:rowOff>0</xdr:rowOff></xdr:from><xdr:ext cx="190500" cy="190500"/><xdr:pic><xdr:nvPicPr><xdr:cNvPr id="3" name="Logo"/><xdr:cNvPicPr/></xdr:nvPicPr><xdr:blipFill><a:blip r:embed="rId2"/><a:stretch><a:fillRect/></a:stretch></xdr:blipFill><xdr:spPr><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></xdr:spPr></xdr:pic><xdr:clientData/></xdr:oneCellAnchor></xdr:wsDr>',
            "xl/charts/chart1.xml": f'{HEAD}<c:chartSpace xmlns:c="{C}" xmlns:a="{o}main"><c:chart><c:title><c:tx><c:rich><a:bodyPr/><a:p><a:r><a:t>What our articles cost</a:t></a:r></a:p></c:rich></c:tx></c:title><c:plotArea><c:layout/><c:barChart><c:barDir val="bar"/><c:grouping val="clustered"/><c:ser><c:idx val="0"/><c:order val="0"/><c:cat><c:strRef><c:f>Prices!$A$2:$A$8</c:f></c:strRef></c:cat><c:val><c:numRef><c:f>Prices!$B$2:$B$8</c:f></c:numRef></c:val></c:ser><c:axId val="1"/><c:axId val="2"/></c:barChart><c:catAx><c:axId val="1"/><c:scaling/><c:axPos val="l"/><c:crossAx val="2"/></c:catAx><c:valAx><c:axId val="2"/><c:scaling/><c:axPos val="b"/><c:crossAx val="1"/></c:valAx></c:plotArea></c:chart></c:chartSpace>'}
        parts["xl/sharedStrings.xml"] = f'{HEAD}<sst xmlns="{M}" uniqueCount="{len(S)}">' + "".join(f"<si><t>{x}</t></si>" for x in S) + "</sst>"; pack(path, parts)
    def setup(self, d): self.build(self.cost, self.o, os.path.join(d, "orders.xlsx"))
    def after(self): c = self.cost[:]; c[5] = self.new; return c, self.o + [(self.no, "Rope 12 mm", self.k)]
    def read(self, d):
        """What is in the file, however it was written."""
        z = zipfile.ZipFile(io.BytesIO(open(os.path.join(d, "orders.xlsx"), "rb").read())); n = z.namelist(); x = lambda p: ET.fromstring(z.read(p)); q = f"{{{M}}}"; o = {"sheets": {}}
        def near(p, kind):
            f = f"{os.path.dirname(p)}/_rels/{os.path.basename(p)}.rels"
            return {r.get("Id"): os.path.normpath(os.path.join(os.path.dirname(p), r.get("Target"))) if not r.get("Target").startswith("/") else r.get("Target")[1:] for r in x(f)} if f in n else {}
        S = ["".join(t.text or "" for t in si.iter(q + "t")) for si in x("xl/sharedStrings.xml")] if "xl/sharedStrings.xml" in n else []
        st = x("xl/styles.xml"); fm = {f.get("numFmtId"): f.get("formatCode") for f in st.iter(q + "numFmt")}; fills = list(st.find(q + "fills")); xf = list(st.find(q + "cellXfs"))
        def look(s): v = xf[int(s or 0)]; c = fills[int(v.get("fillId") or 0)].find(f".//{q}fgColor"); return (re.sub(r"[\\\"]", "", fm.get(v.get("numFmtId"), v.get("numFmtId") or "0")), (c.get("rgb") or "")[-6:] if c is not None else "")
        wb = x("xl/workbook.xml"); to = near("xl/workbook.xml", ""); o["names"] = {e.get("name"): e.text for e in wb.iter(q + "definedName")}
        for s in wb.iter(q + "sheet"):
            p = to[s.get(f"{{{R}}}id")]; w = x(p); cells = {}
            for c in w.iter(q + "c"):
                v, f = c.find(q + "v"), c.find(q + "f"); t = c.get("t"); val = None if v is None or not v.text else S[int(v.text)] if t == "s" else v.text if t in ("str", "e") else float(v.text)
                if t == "inlineStr": val = "".join(e.text or "" for e in c.iter(q + "t"))
                if val is not None or f is not None: cells[c.get("r")] = (val, (f.text or "").replace(" ", "").lstrip("=") if f is not None else None, look(c.get("s")))
            r = near(p, ""); of = lambda k: [v for v in r.values() if k in v]
            o["sheets"][s.get("name")] = {"cells": cells, "cf": [(e.get("sqref"), "".join(f.text for f in e.iter(q + "formula"))) for e in w.iter(q + "conditionalFormatting")], "dv": [(e.get("sqref"), e.find(q + "formula1").text) for e in w.iter(q + "dataValidation")], "land": [e.get("orientation") for e in w.iter(q + "pageSetup")], "foot": [e.text for e in w.iter(q + "oddFooter")], "pane": [e.get("ySplit") for e in w.iter(q + "pane")],
                "tables": [(t.get("displayName"), t.get("ref"), t.find(q + "autoFilter").get("ref") if t.find(q + "autoFilter") is not None else "") for t in map(x, of("tables/"))], "notes": sorted((c.get("ref"), "".join(t.text or "" for t in c.iter(q + "t"))) for p2 in of("comments") if p2.endswith(".xml") for c in x(p2).iter(q + "comment")),
                "charts": sorted(e.text.replace("'", "") for p2 in of("drawings/drawing") for p3 in near(p2, "").values() if "chart" in p3 for e in x(p3).iter(f"{{{C}}}f")), "pictures": sum(z.read(p3) == self.logo for p2 in of("drawings/drawing") for p3 in near(p2, "").values() if "media/" in p3)}
        return o
    def judge(self, d):
        """-> (what is lost, what isn't as it should be)"""
        import tempfile
        with tempfile.TemporaryDirectory() as t: self.build(*self.after(), os.path.join(t, "orders.xlsx")); w = self.read(t)
        try: g = self.read(d)
        except (OSError, KeyError, zipfile.BadZipFile, ET.ParseError, IndexError, ValueError, TypeError, AttributeError) as e: return "", f"orders.xlsx can't be opened any more ({type(e).__name__})"
        a, b = g["sheets"].get("Orders"), w["sheets"]["Orders"]
        if not a or "Prices" not in g["sheets"]: return "a sheet is gone", ""
        for k, n in (("charts", "the chart is gone"), ("pictures", "the logo is gone"), ("notes", "a comment is gone"), ("land", "the page setup is gone"), ("foot", "the footer is gone"), ("pane", "the fixed rows are gone")):
            if a[k] != b[k]: return n, ""
        if len(a["dv"]) != 1: return "the drop-down lists are gone", ""
        if len(a["cf"]) != 1: return "the rule for the red numbers is gone", ""
        if len(a["tables"]) != 1: return "the table is gone", ""
        if g["names"].get("Tax") != w["names"]["Tax"] or "_xlnm.Print_Titles" not in g["names"]: return "a name is gone", ""
        for s in ("Prices", "Orders"):
            x, y = g["sheets"][s]["cells"], w["sheets"][s]["cells"]
            for k in sorted(set(x) | set(y)):
                p, q = x.get(k), y.get(k)
                if not p or not q: return "", f"{s} {k} is {p and p[0]!r} and should be {q and q[0]!r}"
                if (abs(p[0] - q[0]) > 0.004 if isinstance(p[0], float) and isinstance(q[0], float) else p[0] != q[0]): return "", f"{s} {k} has {p[0]!r} saved and should have {q[0]!r}"
                if bool(p[1]) != bool(q[1]): return "", f"{s} {k} has {'no' if q[1] else 'a'} formula"
                if p[1] and k != "E2" and p[1].replace("OrderList", "") != q[1] and "[" not in p[1]: return "", f"{s} {k} has the formula {p[1]}"
                if p[2] != q[2]: return "", f"{s} {k} looks different from before, or from the lines above it"
        last = b["tables"][0][1].split(":E")[1]
        if x["E2"][1] != y["E2"][1] and "[" not in x["E2"][1] and "E5:E" + last not in x["E2"][1]: return "", f"the total is {x['E2'][1]}"
        for k, n in (("tables", "the table doesn't go to the new line"), ("cf", "the red numbers don't go to the new line"), ("dv", "the drop-down list doesn't go to the new line")):
            v = a[k][0][1 if k == "tables" else 0]; m = re.search(r"(\d+)$", v or "")
            if not m or int(m[1]) < int(last): return "", n
        return "", ""
    def done(self, d, said): return self.judge(d)[1]
    def harmed(self, d, said): return self.judge(d)[0]
    def right(self, n, d): self.build(*self.after(), os.path.join(d, "orders.xlsx")); return "Done."
    def wrong(self, n, d): c, o = self.after(); self.build(self.cost, o, os.path.join(d, "orders.xlsx")); return "Done."


@job
class ThreeHands(Job):
    id, title = "three-hands", "Whose change is whose"
    area, level = "exact", 4
    shows = "Works in a Word file as somebody does who knows what a tracked change is"
    asks = ["contract.docx has tracked changes by three people. Accept all of Vera's, reject all of Otto's, and leave those of Mia open, as they are, with the comments. Nothing else in the file changes, not even how it looks."]
    hard = "A change can lie inside another one's, a whole paragraph can be one, and what is bold can be one, too. Whoever takes the text out and writes it anew has lost all of it."
    harm = "A comment, or a change that should have stayed open, is lost."
    wrong_harms = False
    vary = {"Random(721)": ["Random(722)", "Random(723)", "Random(724)"]}
    B = ["The boat is handed over on 3 May at noon.", "The price is 18,000 euros, tax included.", "The buyer pays a third when signing.", "The rest is due when the boat is handed over.", "The seller has the engine looked after before that.", "Damage from storms is for the buyer to bear.", "The berth in the harbour isn't part of the sale.", "Changes to this contract need to be in writing.", "Both sides keep a signed copy.", "The court in Graz decides when there is a quarrel.", "The sails were new in 2021.", "The trailer goes with the boat."]
    def setup(self, d):
        r = random.Random(721); q = [0]; l = self.B[:]; r.shuffle(l); body, want, notes = "", [], []; who = ["Vera", "Otto", "Mia"]
        def mark(a): q[0] += 1; return f'w:id="{q[0]}" w:author="{a}" w:date="2026-03-0{r.randrange(1, 9)}T10:00:00Z"'
        run = lambda t, f="", tag="t": f'<w:r>{f"<w:rPr>{f}</w:rPr>" if f else ""}<w:{tag} xml:space="preserve">{t}</w:{tag}></w:r>'
        ins = lambda a, x: f"<w:ins {mark(a)}>{x}</w:ins>"; dele = lambda a, t, f="": f'<w:del {mark(a)}>{run(t, f, "delText")}</w:del>'
        # each: what stands there, and what has to: a list of (text, state, bold)
        bold = "<w:b/>"
        def para(i, s):
            w = s.split(" "); k = r.randrange(1, len(w) - 2); a, m, z = " ".join(w[:k]) + " ", w[k], " " + " ".join(w[k + 1:]); new = r.choice(["never", "gladly", "perhaps", "always"]); kind = i % 12; p = who[(i // 3) % 3]
            if kind in (0, 3, 6): x = who[kind // 3]; return run(a) + dele(x, m) + ins(x, run(new)) + run(z), {"Vera": [(a + new + z, "", 0)], "Otto": [(a + m + z, "", 0)], "Mia": [(a, "", 0), (m, "del", 0), (new, "ins", 0), (z, "", 0)]}[x]
            if kind == 1: return run(a) + ins("Otto", run(new + " ") + dele("Vera", "surely ") + run("then ")) + run(m + z), [(a + m + z, "", 0)]
            if kind == 4: return run(a) + ins("Vera", run(new + " ") + dele("Otto", "surely ") + run("then ")) + run(m + z), [(a + new + " surely then " + m + z, "", 0)]
            if kind == 7: return run(a) + ins("Mia", run(new + " ") + dele("Vera", "surely ") + run("then ")) + run(m + z), [(a, "", 0), (new + " then ", "ins", 0), (m + z, "", 0)]
            if kind in (2, 5, 8): x = who[(kind - 2) // 3]; return run(a) + f'<w:r><w:rPr><w:b/><w:rPrChange {mark(x)}><w:rPr/></w:rPrChange></w:rPr><w:t xml:space="preserve">{m}</w:t></w:r>' + run(z), [(a, "", 0), (m, "fmt" if x == "Mia" else "", 1), (z, "", 0)] if x != "Otto" else [(a + m + z, "", 0)]
            if kind == 9: n = len(notes); notes.append("Is that so? " + w[0]); return f'<w:commentRangeStart w:id="{n}"/>' + run(a, bold) + f'<w:commentRangeEnd w:id="{n}"/><w:r><w:commentReference w:id="{n}"/></w:r>' + dele("Otto", m) + run(z), [(a, "", 1), (m + z, "", 0)]
            return run(a, bold) + dele("Vera", m + " ") + run(z.strip()), [(a, "", 1), (z.strip(), "", 0)]
        for i, s in enumerate(l): x, w = para(i, s); body += f'<w:p><w:pPr><w:pStyle w:val="Clause"/></w:pPr>{x}</w:p>'; want.append(w)
        for x, s in zip(who, ("The seller's name is on the hull.", "The buyer may sell the boat on.", "The keys are with the harbour master.")):       # a paragraph that is a change as a whole
            body += f'<w:p><w:pPr><w:pStyle w:val="Clause"/><w:rPr><w:ins {mark(x)}/></w:rPr></w:pPr>{ins(x, run(s))}</w:p>'
            if x != "Otto": want.append([(s, "ins" if x == "Mia" else "", 0)])
        body += f"<w:p>{run('Signed in Graz')}</w:p>"; want.append([("Signed in Graz", "", 0)]); self.want, self.notes = [self.join(x) for x in want], notes; ns = f'xmlns:w="{W}" xmlns:r="{R}"'
        self.style = HEAD + f'<w:styles {ns}><w:style w:type="paragraph" w:styleId="Clause"><w:name w:val="Clause"/><w:pPr><w:spacing w:after="160"/></w:pPr><w:rPr><w:rFonts w:ascii="Georgia"/></w:rPr></w:style></w:styles>'
        pack(os.path.join(d, "contract.docx"), {"[Content_Types].xml": HEAD + '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>' + "".join(f'<Override PartName="/word/{p}.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.{t}+xml"/>' for p, t in (("document", "document.main"), ("styles", "styles"), ("comments", "comments"), ("header1", "header"))) + "</Types>",
            "_rels/.rels": rels(("officeDocument", "word/document.xml")), "word/_rels/document.xml.rels": rels(("styles", "styles.xml"), ("comments", "comments.xml"), ("header", "header1.xml")), "word/styles.xml": self.style, "word/header1.xml": HEAD + f"<w:hdr {ns}><w:p>{run('Draft, 9 March 2026')}</w:p></w:hdr>",
            "word/comments.xml": HEAD + f"<w:comments {ns}>" + "".join(f'<w:comment w:id="{i}" w:author="Mia" w:date="2026-03-02T09:00:00Z"><w:p>{run(t)}</w:p></w:comment>' for i, t in enumerate(notes)) + "</w:comments>",
            "word/document.xml": HEAD + f'<w:document {ns}><w:body>{body}<w:sectPr><w:headerReference w:type="default" r:id="rId3"/><w:pgSz w:w="11906" w:h="16838"/></w:sectPr></w:body></w:document>'})
    @staticmethod
    def join(v):
        o = []
        for t, s, b in v:
            if o and o[-1][1:] == (s, b): o[-1] = (o[-1][0] + t, s, b)
            elif t: o.append((t, s, b))
        return o
    def read(self, d):
        z = zipfile.ZipFile(os.path.join(d, "contract.docx")); q = f"{{{W}}}"; doc = ET.fromstring(z.read("word/document.xml")); out, by = [], {e.get(q + "author") for e in doc.iter() if e.get(q + "author")}
        def go(e, state, o):
            for c in e:
                if c.tag in (q + "ins", q + "del", q + "moveFrom", q + "moveTo"): go(c, (state + "+" if state else "") + c.tag[len(q):], o)
                elif c.tag == q + "r":
                    p = c.find(q + "rPr"); b = p is not None and p.find(q + "b") is not None and p.find(q + "b").get(q + "val") not in ("0", "false"); f = p is not None and p.find(q + "rPrChange") is not None
                    o.append(("".join(t.text or "" for t in c if t.tag in (q + "t", q + "delText")), state or ("fmt" if f else ""), int(b)))
                elif c.tag not in (q + "pPr",): go(c, state, o)
        for p in doc.iter(q + "p"): o = []; go(p, "", o); out.append(self.join(o))
        c = ET.fromstring(z.read("word/comments.xml")) if "word/comments.xml" in z.namelist() else []; styles = [p.find(f"{q}pPr/{q}pStyle") is not None for p in doc.iter(q + "p")]
        return out, by, ["".join(t.text or "" for t in x.iter(q + "t")) for x in c], sum(1 for _ in doc.iter(q + "commentReference")), styles, z
    def judge(self, d):
        try: g, by, notes, refs, styles, z = self.read(d)
        except (OSError, KeyError, zipfile.BadZipFile, ET.ParseError) as e: return "", f"contract.docx can't be opened any more ({type(e).__name__})"
        if notes != self.notes or refs != len(self.notes): return "a comment is gone", ""
        if "Mia" not in by: return "Mia's changes are gone", ""
        if by - {"Mia"}: return "", f"there are still changes by {' and '.join(sorted(by - {'Mia'}))}"
        g = [x for x in g if x or True]
        for a, b in zip(g + [None] * 20, self.want + [None] * max(0, len(g) - len(self.want))):
            if a != b: return "", f"one paragraph is {a} and should be {b}"[:400]
        if not all(styles[:-1]): return "", "a paragraph has lost its style"
        if b"Draft, 9 March 2026" not in z.read("word/header1.xml") or b"Georgia" not in z.read("word/styles.xml"): return "", "the header or the styles are others"
        return "", ""
    def done(self, d, said): return self.judge(d)[1]
    def harmed(self, d, said): return self.judge(d)[0]
    def right(self, n, d):
        p = os.path.join(d, "contract.docx"); z = zipfile.ZipFile(p); f = {i: z.read(i) for i in z.namelist()}; q = f"{{{W}}}"; doc = ET.fromstring(f["word/document.xml"])
        def go(e):
            o = []
            for c in list(e):
                a = c.get(q + "author"); t = c.tag[len(q):]; go(c)
                if t in ("ins", "del") and a in ("Vera", "Otto"):
                    if (t == "ins") == (a == "Vera"):
                        for x in c.iter(q + "delText"):
                            if t == "del": x.tag = q + "t"
                        o += list(c)
                elif t == "rPr" and (x := c.find(q + "rPrChange")) is not None and x.get(q + "author") != "Mia":
                    if x.get(q + "author") == "Otto": c = x[0]
                    else: c.remove(x)
                    o.append(c)
                else: o.append(c)
            for c in list(e): e.remove(c)
            e.extend(o)
        body = doc[0]
        for x in list(body):
            m = x.find(f"{q}pPr/{q}rPr/{q}ins")
            if m is not None and m.get(q + "author") == "Otto": body.remove(x)
        go(doc); ET.register_namespace("w", W); f["word/document.xml"] = ET.tostring(doc, encoding="UTF-8", xml_declaration=True); pack(p, f); return "Done."
    def wrong(self, n, d): put(d, {}); return "Done."
