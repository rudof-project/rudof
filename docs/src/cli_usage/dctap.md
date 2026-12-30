# rudof dctap

`rudof dctap` reads a [DCTAP (Dublin Core Tabular Application Profile)](https://www.dublincore.org/specifications/dctap/) and shows its shapes.

A DCTAP profile is a table that describes the structure of the data. Each row describes one property of a shape, and its constraints.

## Example

This table has two shapes, `Person` and `Company`. The shape `Person` has five properties:

| shapeId | propertyId | valueShape | valueDatatype | valueConstraint | mandatory | repeatable |
|---|---|---|---|---|---|---|
| Person | name | | xsd:string | | true | false |
| | birthDate | | xsd:date | | false | false |
| | gender | | | male female other | false | false |
| | knows | Person | | | false | true |
| | worksFor | Company | | | false | true |
| Company | founder | Person | | | false | false |

The file `user.csv` has the same table as CSV:

```csv
shapeId,propertyId,valueShape,valueDatatype,valueConstraint,mandatory,repeatable
Person,name,,xsd:string,,true,false
,birthDate,,xsd:date,,false,false
,gender,,,male female other,false,false
,knows,Person,,,false,true
,worksFor,Company,,,false,true
Company,founder,Person,,,false,false
```

This command shows the shapes:

```sh
$ rudof dctap -s user.csv
Shape(Person)
 name xsd:string
 birthDate xsd:date ?
 gender [male female other]?
 knows @Person *
 worksFor @Company *
Shape(Company)
 founder @Person ?
```

A property that is not mandatory has `?`. A repeatable property has `*`, or `+` if it is also mandatory.

To write the profile as CSV with the columns of DCTAP, use `-r csv`.

## Spreadsheets

rudof also reads spreadsheet files such as `xlsx`. For example, this command reads the file [`examples/user.xlsx`](https://github.com/rudof-project/rudof/tree/master/examples/user.xlsx):

```sh
rudof dctap -s examples/user.xlsx -f xlsx
```

## Convert a profile

The [`convert`](convert.md#from-dctap) command converts profiles to and from ShEx, SHACL, rdf-config and CoShaMo. It also draws them.

## Use the loaded profile

`--source-file` is optional. In [`rudof shell`](./shell.md), `dctap` without it shows the profile that is already loaded.

## Configuration file

`--config-file` (`-c`) passes a [configuration file](../general/configuration.md). The `[tap]` table has the keys for DCTAP:

- `delimiter`: the character between columns. The default is `,`. Another typical value is `;`.
- `quote`: the quote character. The default is `"`.
- `flexible`: if it is `false`, each row must have the same number of cells. The default is `true`.
- `picklist_delimiter`: the character between the values of a picklist. The default is `|`.
- `value_shape_delimiter`: the character between the shapes of a `valueShape` cell. The default is a space.

These keys are experimental, and they can change:

- `property_placeholders`: a table of names that rudof replaces in the `propertyId` column. Each name has a `stem`. rudof replaces the name with the stem and a number.
- `empty_property_placeholder`: a `stem` for the rows without a `propertyId`.

For example, in `pending.csv` two properties do not have their final name. They have the name `x`:

```csv
shapeId,propertyId,valueDatatype,mandatory,repeatable
Person,name,xsd:string,true,false
,x,xsd:date,false,false
,x,xsd:integer,false,false
```

This is `dctap.toml`:

```toml
[tap]
delimiter = ","
picklist_delimiter = "|"

[tap.property_placeholders.x]
stem = "pending"
```

rudof gives a different name to each `x`:

```sh
$ rudof dctap -s pending.csv -c dctap.toml
Shape(Person)
 name xsd:string
 pending0 xsd:date ?
 pending1 xsd:integer ?
```

The [configuration reference](../references/config.md#tap--dctap-csv-handling) has all the keys.

## Options

```text
$ rudof dctap --help
Arguments for the `dctap` command

Usage: rudof dctap [OPTIONS]

Options:
  -s, --source-file <FILE>      DCTap source file. If omitted, shows the currently loaded DCTap
  -f, --format <FORMAT>         DCTap file format [default: csv] [possible values: csv, xlsx, xlsb, xlsm, xls]
  -r, --result-format <FORMAT>  Output results format [default: internal] [possible values: internal, json, csv]
  -c, --config-file <FILE>      Config file name
  -o, --output-file <FILE>      Output file name, default = terminal
      --force-overwrite         Force overwrite to output file if it already exists
  -h, --help                    Print help
```

## See also

- [`rudof convert`](./convert.md#from-dctap): convert a profile to other languages, and draw it.
- [Configuration reference](../references/config.md#tap--dctap-csv-handling): the keys of the `[tap]` table.
