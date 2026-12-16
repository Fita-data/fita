#!/usr/bin/env python3
"""Writes the spreadsheet fixtures of tests/sheet.rs: clientes.xlsx,
clientes.xls and clientes.ods, the same invented customers in each.

    python3 -m venv .venv && .venv/bin/pip install openpyxl xlwt
    .venv/bin/python tests/fixtures/make_sheets.py

The first sheet, Notas, is empty. The second, Clientes, has a title in row
1, the column names in row 3 and data from row 4, with an empty row 6, a
postcode saved as a number (8001), dates, an amount, booleans and, in the
.xlsx, a #N/A error cell. Every name and tax id is made up.
"""

import datetime
import zipfile
from pathlib import Path
from xml.sax.saxutils import escape

HERE = Path(__file__).parent
HEADER = ["id", "razon_social", "cp", "alta", "importe", "activo", "nota"]
ROWS = [
    [1, "Ferretería Lunaverde SL", 8001, datetime.date(2024, 3, 12), 1234.5, True, "#N/A"],
    [2, "Panadería Peñalisa SA", 28001, datetime.datetime(2024, 3, 12, 10, 30), 1000, False, ""],
    None,
    [3, "Transportes Tejarín SLU", 46001, datetime.date(2025, 1, 2), 0.1, True, "NULL"],
]


def xlsx():
    import openpyxl

    book = openpyxl.Workbook()
    book.active.title = "Notas"
    sheet = book.create_sheet("Clientes")
    sheet["A1"] = "Clientes exportados"
    for column, name in enumerate(HEADER, start=1):
        sheet.cell(row=3, column=column, value=name)
    for offset, row in enumerate(ROWS):
        if row is None:
            continue
        for column, value in enumerate(row, start=1):
            if value == "":
                continue
            cell = sheet.cell(row=4 + offset, column=column, value=value)
            if isinstance(value, datetime.datetime):
                cell.number_format = "yyyy-mm-dd hh:mm"
            elif isinstance(value, datetime.date):
                cell.number_format = "yyyy-mm-dd"
    book.save(HERE / "clientes.xlsx")


def xls():
    import xlwt

    book = xlwt.Workbook()
    book.add_sheet("Notas")
    sheet = book.add_sheet("Clientes")
    date = xlwt.easyxf(num_format_str="yyyy-mm-dd")
    datetime_style = xlwt.easyxf(num_format_str="yyyy-mm-dd hh:mm")
    sheet.write(0, 0, "Clientes exportados")
    for column, name in enumerate(HEADER):
        sheet.write(2, column, name)
    for offset, row in enumerate(ROWS):
        if row is None:
            continue
        for column, value in enumerate(row):
            if value in ("", "#N/A"):
                continue
            if isinstance(value, datetime.datetime):
                sheet.write(3 + offset, column, value, datetime_style)
            elif isinstance(value, datetime.date):
                sheet.write(3 + offset, column, value, date)
            else:
                sheet.write(3 + offset, column, value)
    book.save(str(HERE / "clientes.xls"))


def ods():
    def cell(value):
        if value in ("", "#N/A", None):
            return "<table:table-cell/>"
        if isinstance(value, bool):
            text = "true" if value else "false"
            return f'<table:table-cell office:value-type="boolean" office:boolean-value="{text}"><text:p>{text.upper()}</text:p></table:table-cell>'
        if isinstance(value, datetime.datetime):
            iso = value.isoformat()
            return f'<table:table-cell office:value-type="date" office:date-value="{iso}"><text:p>{iso}</text:p></table:table-cell>'
        if isinstance(value, datetime.date):
            iso = value.isoformat()
            return f'<table:table-cell office:value-type="date" office:date-value="{iso}"><text:p>{iso}</text:p></table:table-cell>'
        if isinstance(value, (int, float)):
            return f'<table:table-cell office:value-type="float" office:value="{value}"><text:p>{value}</text:p></table:table-cell>'
        return f'<table:table-cell office:value-type="string"><text:p>{escape(value)}</text:p></table:table-cell>'

    def row(values):
        return "<table:table-row>" + "".join(cell(v) for v in values) + "</table:table-row>"

    rows = [row(["Clientes exportados"]), row([]), row(HEADER)]
    rows += [row(r if r is not None else []) for r in ROWS]
    content = f"""<?xml version="1.0" encoding="UTF-8"?>
<office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" office:version="1.2">
<office:body><office:spreadsheet>
<table:table table:name="Notas"><table:table-row><table:table-cell/></table:table-row></table:table>
<table:table table:name="Clientes">{''.join(rows)}</table:table>
</office:spreadsheet></office:body></office:document-content>
"""
    manifest = """<?xml version="1.0" encoding="UTF-8"?>
<manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0" manifest:version="1.2">
<manifest:file-entry manifest:full-path="/" manifest:media-type="application/vnd.oasis.opendocument.spreadsheet"/>
<manifest:file-entry manifest:full-path="content.xml" manifest:media-type="text/xml"/>
</manifest:manifest>
"""
    with zipfile.ZipFile(HERE / "clientes.ods", "w") as archive:
        archive.writestr(
            zipfile.ZipInfo("mimetype"), "application/vnd.oasis.opendocument.spreadsheet"
        )
        archive.writestr("META-INF/manifest.xml", manifest, zipfile.ZIP_DEFLATED)
        archive.writestr("content.xml", content, zipfile.ZIP_DEFLATED)


if __name__ == "__main__":
    xlsx()
    xls()
    ods()
