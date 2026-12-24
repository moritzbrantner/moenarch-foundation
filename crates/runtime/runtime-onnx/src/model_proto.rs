//! Minimal protobuf reader for the parts of an ONNX model file that metadata inspection needs.
//!
//! It works without ONNX Runtime, so a model can be inspected when no session can be created.

use std::collections::BTreeMap;

use crate::error::{OnnxRuntimeError, Result};
use crate::metadata::{OnnxDimension, OnnxIoInfo, OnnxSessionMetadata};
use crate::tensor::OnnxTensorElementType;

pub(crate) fn parse_model_metadata(bytes: &[u8]) -> Result<OnnxSessionMetadata> {
    Ok(parse_model(bytes)?.metadata)
}

pub(crate) fn parse_model_graph_diagnostics(bytes: &[u8]) -> Result<OnnxGraphDiagnostics> {
    Ok(parse_model(bytes)?.graph_diagnostics)
}

struct ParsedModel {
    metadata: OnnxSessionMetadata,
    graph_diagnostics: OnnxGraphDiagnostics,
}

fn parse_model(bytes: &[u8]) -> Result<ParsedModel> {
    let mut reader = ProtoReader::new(bytes);
    let mut graph = None;
    let mut opsets = BTreeMap::new();
    while let Some((field, wire_type)) = reader.read_key()? {
        match (field, wire_type) {
            (7, WIRE_LEN) => graph = Some(parse_graph(reader.read_len_bytes()?)?),
            (8, WIRE_LEN) => {
                let (domain, version) = parse_opset_import(reader.read_len_bytes()?)?;
                let domain = display_domain(&domain);
                let version = version
                    .map(|version| version.to_string())
                    .unwrap_or_else(|| "unknown".to_string());
                opsets.insert(domain, version);
            }
            _ => reader.skip_value(wire_type)?,
        }
    }
    let mut graph =
        graph.ok_or_else(|| malformed_proto("ONNX ModelProto is missing graph field"))?;
    graph.graph_diagnostics.opsets = opsets;
    Ok(graph)
}

fn parse_graph(bytes: &[u8]) -> Result<ParsedModel> {
    let mut reader = ProtoReader::new(bytes);
    let mut metadata = OnnxSessionMetadata::default();
    let mut graph_diagnostics = OnnxGraphDiagnostics::default();
    while let Some((field, wire_type)) = reader.read_key()? {
        match (field, wire_type) {
            (1, WIRE_LEN) => {
                let node = parse_node(reader.read_len_bytes()?)?;
                graph_diagnostics.node_count += 1;
                *graph_diagnostics
                    .op_counts
                    .entry(empty_to_unknown(node.op_type))
                    .or_default() += 1;
                *graph_diagnostics
                    .domain_counts
                    .entry(display_domain(&node.domain))
                    .or_default() += 1;
            }
            (5, WIRE_LEN) => {
                parse_tensor_initializer(reader.read_len_bytes()?)?;
                graph_diagnostics.initializer_count += 1;
            }
            (11, WIRE_LEN) => metadata
                .inputs
                .push(parse_value_info(reader.read_len_bytes()?)?),
            (12, WIRE_LEN) => metadata
                .outputs
                .push(parse_value_info(reader.read_len_bytes()?)?),
            _ => reader.skip_value(wire_type)?,
        }
    }
    Ok(ParsedModel {
        metadata,
        graph_diagnostics,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct OnnxGraphDiagnostics {
    op_counts: BTreeMap<String, usize>,
    domain_counts: BTreeMap<String, usize>,
    opsets: BTreeMap<String, String>,
    initializer_count: usize,
    node_count: usize,
}

impl OnnxGraphDiagnostics {
    pub(crate) fn to_lines(&self) -> Vec<String> {
        vec![
            format!("onnxGraphOps={}", format_counts(&self.op_counts)),
            format!("onnxGraphDomains={}", format_counts(&self.domain_counts)),
            format!("onnxGraphOpsets={}", format_key_values(&self.opsets)),
            format!("onnxGraphInitializerCount={}", self.initializer_count),
            format!("onnxGraphNodeCount={}", self.node_count),
        ]
    }
}

#[derive(Default)]
struct ParsedNode {
    op_type: String,
    domain: String,
}

fn parse_node(bytes: &[u8]) -> Result<ParsedNode> {
    let mut reader = ProtoReader::new(bytes);
    let mut node = ParsedNode::default();
    while let Some((field, wire_type)) = reader.read_key()? {
        match (field, wire_type) {
            (1, WIRE_LEN) | (2, WIRE_LEN) => {
                reader.read_string()?;
            }
            (4, WIRE_LEN) => node.op_type = reader.read_string()?,
            (7, WIRE_LEN) => node.domain = reader.read_string()?,
            _ => reader.skip_value(wire_type)?,
        }
    }
    Ok(node)
}

fn parse_opset_import(bytes: &[u8]) -> Result<(String, Option<i64>)> {
    let mut reader = ProtoReader::new(bytes);
    let mut domain = String::new();
    let mut version = None;
    while let Some((field, wire_type)) = reader.read_key()? {
        match (field, wire_type) {
            (1, WIRE_LEN) => domain = reader.read_string()?,
            (2, WIRE_VARINT) => {
                version = Some(
                    i64::try_from(reader.read_varint()?)
                        .map_err(|_| malformed_proto("ONNX opset version does not fit in i64"))?,
                );
            }
            _ => reader.skip_value(wire_type)?,
        }
    }
    Ok((domain, version))
}

fn parse_tensor_initializer(bytes: &[u8]) -> Result<()> {
    let mut reader = ProtoReader::new(bytes);
    while let Some((field, wire_type)) = reader.read_key()? {
        match (field, wire_type) {
            (1, WIRE_VARINT) => {
                i64::try_from(reader.read_varint()?).map_err(|_| {
                    malformed_proto("ONNX initializer dimension does not fit in i64")
                })?;
            }
            (2, WIRE_VARINT) => {
                reader.read_varint()?;
            }
            (8, WIRE_LEN) => {
                reader.read_string()?;
            }
            _ => reader.skip_value(wire_type)?,
        }
    }
    Ok(())
}

fn empty_to_unknown(value: String) -> String {
    if value.is_empty() {
        "<unknown>".to_string()
    } else {
        value
    }
}

fn display_domain(value: &str) -> String {
    if value.is_empty() {
        "<default>".to_string()
    } else {
        value.to_string()
    }
}

fn format_counts(values: &BTreeMap<String, usize>) -> String {
    if values.is_empty() {
        return "<none>".to_string();
    }
    values
        .iter()
        .map(|(name, count)| format!("{name}:{count}"))
        .collect::<Vec<_>>()
        .join(",")
}

fn format_key_values(values: &BTreeMap<String, String>) -> String {
    if values.is_empty() {
        return "<none>".to_string();
    }
    values
        .iter()
        .map(|(name, value)| format!("{name}:{value}"))
        .collect::<Vec<_>>()
        .join(",")
}

fn parse_value_info(bytes: &[u8]) -> Result<OnnxIoInfo> {
    let mut reader = ProtoReader::new(bytes);
    let mut name = String::new();
    let mut element_type = None;
    let mut dimensions = Vec::new();
    while let Some((field, wire_type)) = reader.read_key()? {
        match (field, wire_type) {
            (1, WIRE_LEN) => name = reader.read_string()?,
            (2, WIRE_LEN) => {
                let tensor = parse_type_proto(reader.read_len_bytes()?)?;
                element_type = tensor.element_type;
                dimensions = tensor.dimensions;
            }
            _ => reader.skip_value(wire_type)?,
        }
    }
    Ok(OnnxIoInfo {
        name,
        element_type,
        dimensions,
    })
}

#[derive(Default)]
struct ParsedTensorType {
    element_type: Option<OnnxTensorElementType>,
    dimensions: Vec<OnnxDimension>,
}

fn parse_type_proto(bytes: &[u8]) -> Result<ParsedTensorType> {
    let mut reader = ProtoReader::new(bytes);
    let mut tensor = ParsedTensorType::default();
    while let Some((field, wire_type)) = reader.read_key()? {
        match (field, wire_type) {
            (1, WIRE_LEN) => tensor = parse_tensor_type(reader.read_len_bytes()?)?,
            _ => reader.skip_value(wire_type)?,
        }
    }
    Ok(tensor)
}

fn parse_tensor_type(bytes: &[u8]) -> Result<ParsedTensorType> {
    let mut reader = ProtoReader::new(bytes);
    let mut tensor = ParsedTensorType::default();
    while let Some((field, wire_type)) = reader.read_key()? {
        match (field, wire_type) {
            (1, WIRE_VARINT) => {
                tensor.element_type = match reader.read_varint()? {
                    1 => Some(OnnxTensorElementType::F32),
                    _ => None,
                };
            }
            (2, WIRE_LEN) => tensor.dimensions = parse_tensor_shape(reader.read_len_bytes()?)?,
            _ => reader.skip_value(wire_type)?,
        }
    }
    Ok(tensor)
}

fn parse_tensor_shape(bytes: &[u8]) -> Result<Vec<OnnxDimension>> {
    let mut reader = ProtoReader::new(bytes);
    let mut dimensions = Vec::new();
    while let Some((field, wire_type)) = reader.read_key()? {
        match (field, wire_type) {
            (1, WIRE_LEN) => dimensions.push(parse_dimension(reader.read_len_bytes()?)?),
            _ => reader.skip_value(wire_type)?,
        }
    }
    Ok(dimensions)
}

fn parse_dimension(bytes: &[u8]) -> Result<OnnxDimension> {
    let mut reader = ProtoReader::new(bytes);
    let mut fixed = None;
    let mut symbolic = None;
    while let Some((field, wire_type)) = reader.read_key()? {
        match (field, wire_type) {
            (1, WIRE_VARINT) => {
                fixed =
                    Some(usize::try_from(reader.read_varint()?).map_err(|_| {
                        malformed_proto("ONNX tensor dimension does not fit in usize")
                    })?);
            }
            (2, WIRE_LEN) => symbolic = Some(reader.read_string()?),
            _ => reader.skip_value(wire_type)?,
        }
    }
    if let Some(value) = symbolic.filter(|value| !value.is_empty()) {
        Ok(OnnxDimension::Symbolic(value))
    } else if let Some(value) = fixed {
        Ok(OnnxDimension::Fixed(value))
    } else {
        Ok(OnnxDimension::Unknown)
    }
}

const WIRE_VARINT: u8 = 0;

const WIRE_FIXED64: u8 = 1;

const WIRE_LEN: u8 = 2;

const WIRE_FIXED32: u8 = 5;

struct ProtoReader<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl<'a> ProtoReader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, offset: 0 }
    }

    fn read_key(&mut self) -> Result<Option<(u32, u8)>> {
        if self.offset == self.bytes.len() {
            return Ok(None);
        }
        let key = self.read_varint()?;
        let field = (key >> 3) as u32;
        let wire_type = (key & 0x07) as u8;
        if field == 0 {
            return Err(malformed_proto("protobuf field number must be non-zero"));
        }
        Ok(Some((field, wire_type)))
    }

    fn read_varint(&mut self) -> Result<u64> {
        let mut value = 0_u64;
        for shift in (0..64).step_by(7) {
            let byte = *self
                .bytes
                .get(self.offset)
                .ok_or_else(|| malformed_proto("truncated protobuf varint"))?;
            self.offset += 1;
            value |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Ok(value);
            }
        }
        Err(malformed_proto("protobuf varint exceeds 64 bits"))
    }

    fn read_len_bytes(&mut self) -> Result<&'a [u8]> {
        let len = usize::try_from(self.read_varint()?)
            .map_err(|_| malformed_proto("protobuf length does not fit in usize"))?;
        let end = self
            .offset
            .checked_add(len)
            .ok_or_else(|| malformed_proto("protobuf length overflow"))?;
        let value = self
            .bytes
            .get(self.offset..end)
            .ok_or_else(|| malformed_proto("truncated length-delimited protobuf field"))?;
        self.offset = end;
        Ok(value)
    }

    fn read_string(&mut self) -> Result<String> {
        let bytes = self.read_len_bytes()?;
        std::str::from_utf8(bytes)
            .map(|value| value.to_string())
            .map_err(|_| malformed_proto("protobuf string is not valid UTF-8"))
    }

    fn skip_value(&mut self, wire_type: u8) -> Result<()> {
        match wire_type {
            WIRE_VARINT => {
                self.read_varint()?;
                Ok(())
            }
            WIRE_FIXED64 => self.skip_bytes(8),
            WIRE_LEN => {
                self.read_len_bytes()?;
                Ok(())
            }
            WIRE_FIXED32 => self.skip_bytes(4),
            _ => Err(malformed_proto("unsupported protobuf wire type")),
        }
    }

    fn skip_bytes(&mut self, len: usize) -> Result<()> {
        let end = self
            .offset
            .checked_add(len)
            .ok_or_else(|| malformed_proto("protobuf fixed-width field overflow"))?;
        if end > self.bytes.len() {
            return Err(malformed_proto("truncated fixed-width protobuf field"));
        }
        self.offset = end;
        Ok(())
    }
}

fn malformed_proto(message: impl Into<String>) -> OnnxRuntimeError {
    OnnxRuntimeError::InvalidArgument(format!("malformed ONNX protobuf: {}", message.into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_metadata_parser_reads_feature_input_and_embedding_output() {
        let bytes = model_proto(graph_proto(
            vec![value_info(
                "feats",
                1,
                vec![
                    TestDim::Symbolic("B"),
                    TestDim::Symbolic("T"),
                    TestDim::Fixed(80),
                ],
            )],
            vec![value_info(
                "embs",
                1,
                vec![TestDim::Symbolic("B"), TestDim::Fixed(256)],
            )],
        ));

        let metadata = parse_model_metadata(&bytes).unwrap();

        assert_eq!(metadata.inputs[0].name, "feats");
        assert_eq!(
            metadata.inputs[0].element_type,
            Some(OnnxTensorElementType::F32)
        );
        assert_eq!(
            metadata.inputs[0].dimensions,
            vec![
                OnnxDimension::Symbolic("B".to_string()),
                OnnxDimension::Symbolic("T".to_string()),
                OnnxDimension::Fixed(80),
            ]
        );
        assert_eq!(metadata.outputs[0].name, "embs");
        assert_eq!(
            metadata.outputs[0].dimensions,
            vec![
                OnnxDimension::Symbolic("B".to_string()),
                OnnxDimension::Fixed(256),
            ]
        );
    }

    #[test]
    fn static_metadata_parser_handles_unknown_and_unsupported_types() {
        let bytes = model_proto(graph_proto(
            vec![value_info(
                "tokens",
                7,
                vec![TestDim::Fixed(1), TestDim::Unknown],
            )],
            vec![],
        ));

        let metadata = parse_model_metadata(&bytes).unwrap();

        assert_eq!(metadata.inputs[0].element_type, None);
        assert_eq!(
            metadata.inputs[0].dimensions,
            vec![OnnxDimension::Fixed(1), OnnxDimension::Unknown]
        );
    }

    #[test]
    fn static_metadata_parser_rejects_malformed_protobuf() {
        let err = parse_model_metadata(&[0x3a, 0x80]).unwrap_err();
        assert!(matches!(err, OnnxRuntimeError::InvalidArgument(_)));
        assert!(err.to_string().contains("malformed ONNX protobuf"));
    }

    #[test]
    fn static_graph_parser_aggregates_ops_and_domains() {
        let bytes = model_proto_with_opsets(
            graph_proto_full(
                vec![],
                vec![],
                vec![
                    node_proto("", "Gemm", vec!["x"], vec!["y"]),
                    node_proto("", "Gemm", vec!["y"], vec!["z"]),
                    node_proto("ai.onnx.ml", "Scaler", vec!["z"], vec!["out"]),
                ],
                vec![tensor_initializer("weights", vec![2, 2], 1)],
            ),
            vec![opset_import("", 17), opset_import("ai.onnx.ml", 3)],
        );

        let diagnostics = parse_model_graph_diagnostics(&bytes).unwrap();

        assert_eq!(diagnostics.node_count, 3);
        assert_eq!(diagnostics.initializer_count, 1);
        assert_eq!(diagnostics.op_counts.get("Gemm"), Some(&2));
        assert_eq!(diagnostics.op_counts.get("Scaler"), Some(&1));
        assert_eq!(diagnostics.domain_counts.get("<default>"), Some(&2));
        assert_eq!(diagnostics.domain_counts.get("ai.onnx.ml"), Some(&1));
        assert_eq!(
            diagnostics.opsets.get("<default>").map(String::as_str),
            Some("17")
        );
        assert_eq!(
            diagnostics.opsets.get("ai.onnx.ml").map(String::as_str),
            Some("3")
        );
    }

    #[test]
    fn static_graph_parser_reports_default_domain() {
        let bytes = model_proto(graph_proto_full(
            vec![],
            vec![],
            vec![node_proto("", "Relu", vec!["x"], vec!["y"])],
            vec![],
        ));

        let lines = parse_model_graph_diagnostics(&bytes).unwrap().to_lines();

        assert!(lines.iter().any(|line| line == "onnxGraphOps=Relu:1"));
        assert!(lines
            .iter()
            .any(|line| line == "onnxGraphDomains=<default>:1"));
        assert!(lines
            .iter()
            .any(|line| line == "onnxGraphInitializerCount=0"));
        assert!(lines.iter().any(|line| line == "onnxGraphNodeCount=1"));
    }

    #[test]
    fn static_graph_parser_tolerates_unsupported_initializer_tensor_type() {
        let bytes = model_proto(graph_proto_full(
            vec![],
            vec![],
            vec![],
            vec![tensor_initializer("opaque", vec![1], 99)],
        ));

        let diagnostics = parse_model_graph_diagnostics(&bytes).unwrap();

        assert_eq!(diagnostics.initializer_count, 1);
        assert_eq!(diagnostics.node_count, 0);
    }

    #[test]
    fn static_graph_parser_rejects_malformed_nested_node() {
        let mut malformed_node = varint((4 << 3) | u64::from(WIRE_LEN));
        malformed_node.push(0x80);
        let bytes = model_proto(graph_proto_full(
            vec![],
            vec![],
            vec![malformed_node],
            vec![],
        ));

        let err = parse_model_graph_diagnostics(&bytes).unwrap_err();

        assert!(matches!(err, OnnxRuntimeError::InvalidArgument(_)));
        assert!(err.to_string().contains("malformed ONNX protobuf"));
    }

    enum TestDim<'a> {
        Fixed(u64),
        Symbolic(&'a str),
        Unknown,
    }

    fn model_proto(graph: Vec<u8>) -> Vec<u8> {
        len_field(7, graph)
    }

    fn model_proto_with_opsets(graph: Vec<u8>, opsets: Vec<Vec<u8>>) -> Vec<u8> {
        let mut bytes = model_proto(graph);
        for opset in opsets {
            bytes.extend(len_field(8, opset));
        }
        bytes
    }

    fn graph_proto(inputs: Vec<Vec<u8>>, outputs: Vec<Vec<u8>>) -> Vec<u8> {
        graph_proto_full(inputs, outputs, vec![], vec![])
    }

    fn graph_proto_full(
        inputs: Vec<Vec<u8>>,
        outputs: Vec<Vec<u8>>,
        nodes: Vec<Vec<u8>>,
        initializers: Vec<Vec<u8>>,
    ) -> Vec<u8> {
        let mut bytes = Vec::new();
        for node in nodes {
            bytes.extend(len_field(1, node));
        }
        for initializer in initializers {
            bytes.extend(len_field(5, initializer));
        }
        for input in inputs {
            bytes.extend(len_field(11, input));
        }
        for output in outputs {
            bytes.extend(len_field(12, output));
        }
        bytes
    }

    fn node_proto(domain: &str, op_type: &str, inputs: Vec<&str>, outputs: Vec<&str>) -> Vec<u8> {
        let mut bytes = Vec::new();
        for input in inputs {
            bytes.extend(len_field(1, input.as_bytes().to_vec()));
        }
        for output in outputs {
            bytes.extend(len_field(2, output.as_bytes().to_vec()));
        }
        bytes.extend(len_field(4, op_type.as_bytes().to_vec()));
        if !domain.is_empty() {
            bytes.extend(len_field(7, domain.as_bytes().to_vec()));
        }
        bytes
    }

    fn tensor_initializer(name: &str, dims: Vec<u64>, data_type: u64) -> Vec<u8> {
        let mut bytes = Vec::new();
        for dim in dims {
            bytes.extend(varint_field(1, dim));
        }
        bytes.extend(varint_field(2, data_type));
        bytes.extend(len_field(8, name.as_bytes().to_vec()));
        bytes
    }

    fn opset_import(domain: &str, version: u64) -> Vec<u8> {
        let mut bytes = len_field(1, domain.as_bytes().to_vec());
        bytes.extend(varint_field(2, version));
        bytes
    }

    fn value_info(name: &str, elem_type: u64, dims: Vec<TestDim<'_>>) -> Vec<u8> {
        let mut shape = Vec::new();
        for dim in dims {
            shape.extend(len_field(
                1,
                match dim {
                    TestDim::Fixed(value) => varint_field(1, value),
                    TestDim::Symbolic(value) => len_field(2, value.as_bytes().to_vec()),
                    TestDim::Unknown => Vec::new(),
                },
            ));
        }
        let mut tensor_type = varint_field(1, elem_type);
        tensor_type.extend(len_field(2, shape));
        let type_proto = len_field(1, tensor_type);
        let mut value_info = len_field(1, name.as_bytes().to_vec());
        value_info.extend(len_field(2, type_proto));
        value_info
    }

    fn len_field(field: u64, value: Vec<u8>) -> Vec<u8> {
        let mut bytes = varint((field << 3) | u64::from(WIRE_LEN));
        bytes.extend(varint(value.len() as u64));
        bytes.extend(value);
        bytes
    }

    fn varint_field(field: u64, value: u64) -> Vec<u8> {
        let mut bytes = varint((field << 3) | u64::from(WIRE_VARINT));
        bytes.extend(varint(value));
        bytes
    }

    fn varint(mut value: u64) -> Vec<u8> {
        let mut bytes = Vec::new();
        loop {
            let mut byte = (value & 0x7f) as u8;
            value >>= 7;
            if value != 0 {
                byte |= 0x80;
            }
            bytes.push(byte);
            if value == 0 {
                return bytes;
            }
        }
    }
}
