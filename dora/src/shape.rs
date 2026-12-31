//! Between Arrow, which Dora's messages are made of, and the types of the contract.
use arrow::{
    array::{Array, ArrayRef, AsArray, RecordBatch, RecordBatchOptions, new_empty_array},
    compute::cast,
    datatypes::{DataType, Field as Column, Float64Type, Int64Type, Schema},
    json::{ReaderBuilder, WriterBuilder, writer::JsonArray},
};
use eyre::{Result, WrapErr, bail, ensure};
use rgb_contract::{Base, Contract, Type};
use rusty_goose_blood::Raw;
use serde_json::{Value, json};
use std::sync::Arc;

fn base(c: &Contract, b: &Base) -> DataType {
    match b {
        Base::Bool => DataType::Boolean,
        Base::Int => DataType::Int64,
        Base::Float => DataType::Float64,
        Base::Text => DataType::Utf8,
        Base::Named(n) => match c.record(n) {
            // A choice is its name.
            None => DataType::Utf8,
            Some(r) => DataType::Struct(r.fields.iter().map(|f| Column::new(&f.name, inner(c, &f.ty), true)).collect()),
        },
    }
}

fn inner(c: &Contract, t: &Type) -> DataType {
    match t {
        Type::One(b) | Type::Maybe(b) => base(c, b),
        Type::List(b) => DataType::List(Arc::new(Column::new("item", base(c, b), true))),
    }
}

/// A name that Dora users know, such as `float32`.
pub fn named(name: &str) -> Result<DataType> {
    Ok(match name {
        "float32" => DataType::Float32,
        "float64" => DataType::Float64,
        "int8" => DataType::Int8,
        "int16" => DataType::Int16,
        "int32" => DataType::Int32,
        "int64" => DataType::Int64,
        "uint8" => DataType::UInt8,
        "uint16" => DataType::UInt16,
        "uint32" => DataType::UInt32,
        "uint64" => DataType::UInt64,
        _ => bail!("`{name}` isn't a type for a message. There are float32, float64, int8 to int64, and uint8 to uint64"),
    })
}

fn batch(array: ArrayRef) -> Result<RecordBatch> {
    let schema = Schema::new(vec![Column::new("v", array.data_type().clone(), true)]);
    let options = RecordBatchOptions::new().with_row_count(Some(array.len()));
    Ok(RecordBatch::try_new_with_options(Arc::new(schema), vec![array], &options)?)
}

/// A message with a list of numbers, in the width of the contract. If it has that already, nothing is copied.
pub fn plain(c: &Contract, t: &Type, array: &ArrayRef) -> Result<ArrayRef> {
    let wanted = base(c, t.base());
    let array = cast(array, &wanted).wrap_err_with(|| format!("it holds {}, and the contract says {t:?}", array.data_type()))?;
    ensure!(array.null_count() == 0, "it holds nothing at some places, which the contract can't say");
    Ok(array)
}

/// An empty list of this type.
pub fn none(c: &Contract, t: &Type) -> ArrayRef {
    new_empty_array(&base(c, t.base()))
}

/// The numbers of a list that `plain` returned.
pub fn numbers(array: &ArrayRef) -> Raw<'_> {
    match array.as_primitive_opt::<Float64Type>() {
        Some(floats) => Raw::Floats(floats.values()),
        None => Raw::Ints(array.as_primitive::<Int64Type>().values()),
    }
}

/// A message as a value of the contract. One value is an array of length one, as everywhere in Dora.
pub fn from_arrow(c: &Contract, t: &Type, array: &ArrayRef) -> Result<Value> {
    let wanted = base(c, t.base());
    // Float32 becomes exactly the same number in Float64. Going by its shortest text would change it.
    let array = cast(array, &wanted).wrap_err_with(|| format!("it holds {}, and the contract says {t:?}", array.data_type()))?;
    if array.null_count() > 0 {
        bail!("it holds nothing at some places, which the contract can't say");
    }
    let mut out = Vec::new();
    let mut writer = WriterBuilder::new().with_explicit_nulls(true).build::<_, JsonArray>(&mut out);
    writer.write(&batch(array)?)?;
    writer.finish()?;
    drop(writer);
    let rows: Vec<Value> = if out.is_empty() { Vec::new() } else { serde_json::from_slice(&out)? };
    let mut values: Vec<Value> = rows.into_iter().map(|mut row| row["v"].take()).collect();
    match t {
        Type::List(_) => Ok(Value::Array(values)),
        Type::One(_) | Type::Maybe(_) if values.len() == 1 => Ok(values.remove(0)),
        _ => bail!("it holds {} values, and the contract says one", values.len()),
    }
}

/// A value of the contract as a message.
pub fn to_arrow(c: &Contract, t: &Type, value: &Value, wanted: Option<&DataType>) -> Result<ArrayRef> {
    let own = base(c, t.base());
    let values = match (t, value) {
        (Type::List(_), Value::Array(values)) => values.clone(),
        _ => vec![value.clone()],
    };
    let rows: Vec<Value> = values.into_iter().map(|v| json!({"v": v})).collect();
    let schema = Arc::new(Schema::new(vec![Column::new("v", own.clone(), true)]));
    let mut decoder = ReaderBuilder::new(schema).with_batch_size(rows.len().max(1)).build_decoder()?;
    decoder.serialize(&rows)?;
    let array = match decoder.flush()? {
        Some(batch) => batch.column(0).clone(),
        None => new_empty_array(&own),
    };
    match wanted {
        Some(wanted) => cast(&array, wanted).wrap_err("it can't be sent as the type in RGB_TYPES"),
        None => Ok(array),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arrow::array::{Float32Array, Float64Array, Int64Array, UInt8Array};

    fn contract() -> Contract {
        Contract::read("app a\nchoice C { on, off }\nrecord P { x: float, tags: [text], c: C?, n: int }").unwrap()
    }

    #[test]
    fn every_type_goes_there_and_back() {
        let c = contract();
        let p = json!({"x": 0.1, "tags": ["a", "ü"], "c": null, "n": -3});
        let named = |n: &str| Base::Named(n.into());
        for (t, value) in [
            (Type::One(Base::Float), json!(0.30000000000000004)),
            (Type::One(Base::Float), json!(5e-324)),
            (Type::One(Base::Int), json!(i64::MIN)),
            (Type::One(Base::Bool), json!(true)),
            (Type::One(Base::Text), json!("a \"b\"\n")),
            (Type::One(named("C")), json!("off")),
            (Type::One(named("P")), p.clone()),
            (Type::List(Base::Float), json!([1.0, -2.5])),
            (Type::List(Base::Int), json!([])),
            (Type::List(named("P")), json!([p, p])),
        ] {
            let array = to_arrow(&c, &t, &value, None).unwrap();
            assert_eq!(from_arrow(&c, &t, &array).unwrap(), value, "{t:?}");
        }
    }

    #[test]
    fn other_widths_are_understood_exactly() {
        let c = contract();
        let floats: ArrayRef = Arc::new(Float32Array::from(vec![0.1_f32]));
        assert_eq!(from_arrow(&c, &Type::List(Base::Float), &floats).unwrap(), json!([f64::from(0.1_f32)]));
        let bytes: ArrayRef = Arc::new(UInt8Array::from(vec![0, 255]));
        assert_eq!(from_arrow(&c, &Type::List(Base::Int), &bytes).unwrap(), json!([0, 255]));
        let sent = to_arrow(&c, &Type::List(Base::Int), &json!([0, 255]), Some(&DataType::UInt8)).unwrap();
        assert_eq!(&sent, &bytes);
    }

    #[test]
    fn what_does_not_fit_is_an_error() {
        let c = contract();
        let two: ArrayRef = Arc::new(Int64Array::from(vec![1, 2]));
        assert!(from_arrow(&c, &Type::One(Base::Int), &two).is_err());
        let hole: ArrayRef = Arc::new(Float64Array::from(vec![Some(1.0), None]));
        assert!(from_arrow(&c, &Type::List(Base::Float), &hole).is_err());
    }
}
