//! `multilingual-e5-small` sentence embeddings, run in pure Rust from a verified model directory.
//!
//! The encoder is an ONNX graph run by `tract`; the text is cut into tokens by a Hugging Face
//! `tokenizer.json`. Everything stays on the machine, and no error carries the text being embedded.

use crate::error::AiError;
use crate::models::VerifiedModel;
use followgrid_domain::{EmbeddingProvider, Result};
use tokenizers::{Tokenizer, TruncationParams, TruncationStrategy};
use tract_onnx::prelude::*;

/// Files the manifest must list.
pub const MODEL_FILE: &str = "model.onnx";
pub const TOKENIZER_FILE: &str = "tokenizer.json";

/// Width of the vectors of `multilingual-e5-small`.
pub const DIMENSIONS: usize = 384;

/// Longest input, in tokens, including the two special ones.
const MAX_TOKENS: usize = 512;

/// Cosine similarity from which a passage counts as close to a query. E5 vectors of unrelated
/// texts still score high, so this is above the default of 0; it is a starting value that was
/// not tuned on real meetings.
const MIN_SIMILARITY: f32 = 0.8;

type Plan = std::sync::Arc<TypedSimplePlan>;

/// What each input of the graph is; the graph's own order is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Input {
    Ids,
    Mask,
    TypeIds,
}

pub struct E5EmbeddingProvider {
    plan: Plan,
    inputs: Vec<Input>,
    tokenizer: Tokenizer,
    name: String,
}

impl std::fmt::Debug for E5EmbeddingProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("E5EmbeddingProvider")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

fn runtime(_: impl std::fmt::Display) -> AiError {
    // The runtime's own message can quote tensor contents; the caller gets a fixed one.
    AiError::Runtime("the embedding model failed")
}

impl E5EmbeddingProvider {
    pub fn new(model: &VerifiedModel) -> std::result::Result<Self, AiError> {
        let model_path = model
            .file_path(MODEL_FILE)
            .ok_or(AiError::MissingModelFile(MODEL_FILE))?;
        let tokenizer_path = model
            .file_path(TOKENIZER_FILE)
            .ok_or(AiError::MissingModelFile(TOKENIZER_FILE))?;
        let mut tokenizer = Tokenizer::from_file(tokenizer_path)
            .map_err(|_| AiError::Runtime("the tokenizer could not be loaded"))?;
        tokenizer
            .with_truncation(Some(TruncationParams {
                max_length: MAX_TOKENS,
                strategy: TruncationStrategy::LongestFirst,
                ..TruncationParams::default()
            }))
            .map_err(|_| AiError::Runtime("the tokenizer could not be configured"))?;
        tokenizer.with_padding(None);

        let mut graph = tract_onnx::onnx()
            .model_for_path(model_path)
            .map_err(runtime)?;
        let seq = graph.symbols.sym("S");
        let mut inputs = Vec::new();
        for (i, outlet) in graph
            .input_outlets()
            .map_err(runtime)?
            .to_vec()
            .iter()
            .enumerate()
        {
            let input = match graph.node(outlet.node).name.as_str() {
                "input_ids" => Input::Ids,
                "attention_mask" => Input::Mask,
                "token_type_ids" => Input::TypeIds,
                _ => return Err(AiError::InvalidConfig("the model has an unexpected input")),
            };
            graph
                .set_input_fact(
                    i,
                    InferenceFact::dt_shape(i64::datum_type(), tvec![1.to_dim(), seq.to_dim()]),
                )
                .map_err(runtime)?;
            inputs.push(input);
        }
        if !inputs.contains(&Input::Ids) || !inputs.contains(&Input::Mask) {
            return Err(AiError::InvalidConfig(
                "the model needs input_ids and attention_mask",
            ));
        }
        let plan = graph
            .into_optimized()
            .map_err(runtime)?
            .into_runnable()
            .map_err(runtime)?;
        let provider = Self {
            plan,
            inputs,
            tokenizer,
            name: format!("{}@{}", model.manifest().name, model.manifest().version),
        };
        // One real run settles the output width now, so a wrong model fails at load.
        let width = provider
            .encode("passage: width probe")
            .map_err(|_| AiError::Runtime("the embedding model could not run"))?
            .len();
        if width != DIMENSIONS {
            return Err(AiError::InvalidConfig(
                "the model does not produce 384-dimensional vectors",
            ));
        }
        Ok(provider)
    }

    /// The mean of the token vectors of `prefixed`, as a unit vector.
    fn encode(&self, prefixed: &str) -> std::result::Result<Vec<f32>, AiError> {
        let encoding = self
            .tokenizer
            .encode(prefixed, true)
            .map_err(|_| AiError::Runtime("the text could not be tokenized"))?;
        let len = encoding.get_ids().len();
        if len == 0 {
            return Err(AiError::Runtime("the text has no tokens"));
        }
        let column = |values: &[u32]| -> TractResult<TValue> {
            let data: Vec<i64> = values.iter().map(|v| i64::from(*v)).collect();
            Ok(tract_ndarray::Array2::from_shape_vec((1, len), data)?
                .into_tensor()
                .into())
        };
        let zeros = vec![0u32; len];
        let mut feed: TVec<TValue> = tvec![];
        for input in &self.inputs {
            feed.push(
                column(match input {
                    Input::Ids => encoding.get_ids(),
                    Input::Mask => encoding.get_attention_mask(),
                    Input::TypeIds => &zeros,
                })
                .map_err(runtime)?,
            );
        }
        let out = self.plan.run(feed).map_err(runtime)?;
        let hidden = out[0].to_plain_array_view::<f32>().map_err(runtime)?;
        let shape = hidden.shape();
        if shape.len() != 3 || shape[0] != 1 || shape[1] != len {
            return Err(AiError::Runtime(
                "the embedding model gave an unexpected shape",
            ));
        }
        let mask = encoding.get_attention_mask();
        let kept: f32 = mask.iter().map(|m| *m as f32).sum();
        if kept == 0.0 {
            return Err(AiError::Runtime("the text has no tokens"));
        }
        let mut pooled = vec![0f32; shape[2]];
        for (t, weight) in mask.iter().enumerate() {
            if *weight == 0 {
                continue;
            }
            for (d, sum) in pooled.iter_mut().enumerate() {
                *sum += hidden[[0, t, d]];
            }
        }
        for sum in &mut pooled {
            *sum /= kept;
        }
        let norm = pooled.iter().map(|x| x * x).sum::<f32>().sqrt();
        if !norm.is_finite() || norm == 0.0 {
            return Err(AiError::Runtime(
                "the embedding model gave an unusable vector",
            ));
        }
        Ok(pooled.into_iter().map(|x| x / norm).collect())
    }
}

impl EmbeddingProvider for E5EmbeddingProvider {
    fn model(&self) -> &str {
        &self.name
    }

    fn dimensions(&self) -> usize {
        DIMENSIONS
    }

    fn embed(&self, text: &str) -> Result<Vec<f32>> {
        Ok(self.encode(&format!("passage: {text}"))?)
    }

    fn embed_query(&self, text: &str) -> Result<Vec<f32>> {
        Ok(self.encode(&format!("query: {text}"))?)
    }

    fn min_similarity(&self) -> f32 {
        MIN_SIMILARITY
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::test_support::verified;
    use prost::Message;
    use std::collections::HashMap;
    use tokenizers::models::wordlevel::WordLevel;
    use tokenizers::pre_tokenizers::whitespace::Whitespace;
    use tokenizers::processors::template::TemplateProcessing;
    use tract_onnx::pb;

    const VOCAB: [&str; 9] = [
        "[UNK]", "[CLS]", "[SEP]", "passage", "query", ":", "alpha", "beta", "gamma",
    ];

    /// The stand-in encoder's embedding of token `id`.
    fn row(id: usize, width: usize) -> Vec<f32> {
        (0..width)
            .map(|d| ((id * 7 + d * 3) % 11) as f32 - 4.5)
            .collect()
    }

    fn tokenizer_json() -> Vec<u8> {
        let vocab: HashMap<String, u32> = VOCAB
            .iter()
            .enumerate()
            .map(|(i, w)| ((*w).to_owned(), i as u32))
            .collect();
        let model = WordLevel::builder()
            .vocab(vocab.into_iter().collect())
            .unk_token("[UNK]".into())
            .build()
            .unwrap();
        let mut tokenizer = Tokenizer::new(model);
        tokenizer.with_pre_tokenizer(Some(Whitespace {}));
        tokenizer.with_post_processor(Some(
            TemplateProcessing::builder()
                .try_single("[CLS] $A [SEP]")
                .unwrap()
                .special_tokens(vec![("[CLS]", 1), ("[SEP]", 2)])
                .build()
                .unwrap(),
        ));
        tokenizer.to_string(false).unwrap().into_bytes()
    }

    fn input(name: &str) -> pb::ValueInfoProto {
        value_info(name, pb::tensor_proto::DataType::Int64, &[1])
    }

    /// `[1, S]` for the inputs (a named dimension, as exported models have), `[1, S, width]` for
    /// the output.
    fn value_info(
        name: &str,
        kind: pb::tensor_proto::DataType,
        extra: &[i64],
    ) -> pb::ValueInfoProto {
        use pb::tensor_shape_proto::{Dimension, dimension::Value};
        let mut dims = vec![
            Dimension {
                value: Some(Value::DimValue(1)),
                ..Dimension::default()
            },
            Dimension {
                value: Some(Value::DimParam("seq".into())),
                ..Dimension::default()
            },
        ];
        dims.extend(extra.iter().skip(1).map(|w| Dimension {
            value: Some(Value::DimValue(*w)),
            ..Dimension::default()
        }));
        pb::ValueInfoProto {
            name: name.into(),
            r#type: Some(pb::TypeProto {
                value: Some(pb::type_proto::Value::TensorType(pb::type_proto::Tensor {
                    elem_type: kind as i32,
                    shape: Some(pb::TensorShapeProto { dim: dims }),
                })),
                ..pb::TypeProto::default()
            }),
            ..pb::ValueInfoProto::default()
        }
    }

    /// A graph with the inputs of an exported encoder whose "encoder" is a table lookup:
    /// `last_hidden_state[0, t] = row(input_ids[0, t])`.
    fn model_bytes(width: usize) -> Vec<u8> {
        let table: Vec<f32> = (0..VOCAB.len()).flat_map(|i| row(i, width)).collect();
        let graph = pb::GraphProto {
            name: "lookup".into(),
            node: vec![pb::NodeProto {
                op_type: "Gather".into(),
                input: vec!["table".into(), "input_ids".into()],
                output: vec!["last_hidden_state".into()],
                ..pb::NodeProto::default()
            }],
            initializer: vec![pb::TensorProto {
                name: "table".into(),
                dims: vec![VOCAB.len() as i64, width as i64],
                data_type: pb::tensor_proto::DataType::Float as i32,
                float_data: table,
                ..pb::TensorProto::default()
            }],
            input: vec![
                input("input_ids"),
                input("attention_mask"),
                input("token_type_ids"),
            ],
            output: vec![value_info(
                "last_hidden_state",
                pb::tensor_proto::DataType::Float,
                &[1, width as i64],
            )],
            ..pb::GraphProto::default()
        };
        pb::ModelProto {
            ir_version: 7,
            opset_import: vec![pb::OperatorSetIdProto {
                version: 13,
                ..pb::OperatorSetIdProto::default()
            }],
            graph: Some(graph),
            ..pb::ModelProto::default()
        }
        .encode_to_vec()
    }

    fn provider_with(
        model: &[u8],
        tokenizer: &[u8],
    ) -> std::result::Result<E5EmbeddingProvider, AiError> {
        let (_dir, verified) = verified(&[(MODEL_FILE, model), (TOKENIZER_FILE, tokenizer)]);
        E5EmbeddingProvider::new(&verified)
    }

    fn provider() -> E5EmbeddingProvider {
        provider_with(&model_bytes(DIMENSIONS), &tokenizer_json()).unwrap()
    }

    /// The unit vector of the mean of the rows of `ids`.
    fn expected(ids: &[usize]) -> Vec<f32> {
        let mut mean = vec![0f32; DIMENSIONS];
        for id in ids {
            for (m, v) in mean.iter_mut().zip(row(*id, DIMENSIONS)) {
                *m += v / ids.len() as f32;
            }
        }
        let norm = mean.iter().map(|x| x * x).sum::<f32>().sqrt();
        mean.iter().map(|x| x / norm).collect()
    }

    fn close(a: &[f32], b: &[f32]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-4)
    }

    #[test]
    fn a_passage_and_a_query_get_their_own_prefix_and_the_masked_mean_as_a_unit_vector() {
        let p = provider();
        // [CLS] passage : alpha [SEP], and [CLS] query : alpha [SEP].
        let passage = p.embed("alpha").unwrap();
        assert!(close(&passage, &expected(&[1, 3, 5, 6, 2])));
        let query = p.embed_query("alpha").unwrap();
        assert!(close(&query, &expected(&[1, 4, 5, 6, 2])));
        assert!(!close(&passage, &query));
        let norm = passage.iter().map(|x| x * x).sum::<f32>().sqrt();
        assert!((norm - 1.0).abs() < 1e-4);
        assert_eq!(
            p.embed("alpha beta").unwrap(),
            p.embed("alpha beta").unwrap()
        );
        assert!(close(
            &p.embed("alpha beta").unwrap(),
            &expected(&[1, 3, 5, 6, 7, 2])
        ));
        // A word the vocabulary lacks is the unknown token, not an error.
        assert!(close(
            &p.embed("zebra").unwrap(),
            &expected(&[1, 3, 5, 0, 2])
        ));
    }

    #[test]
    fn the_provider_describes_itself_from_the_signed_manifest() {
        let p = provider();
        assert_eq!(p.model(), "test-model@1.0.0");
        assert_eq!(p.dimensions(), DIMENSIONS);
        assert!(p.min_similarity() > 0.0 && p.min_similarity() < 1.0);
    }

    #[test]
    fn a_long_text_is_cut_at_the_token_limit() {
        let p = provider();
        let few = p.embed(&"alpha ".repeat(600)).unwrap();
        let many = p.embed(&"alpha ".repeat(5_000)).unwrap();
        assert_eq!(few, many);
        // 512 tokens: [CLS] passage : then 508 words, then [SEP].
        let mut ids = vec![1, 3, 5];
        ids.extend(std::iter::repeat_n(6, MAX_TOKENS - 4));
        ids.push(2);
        assert!(close(&few, &expected(&ids)));
    }

    #[test]
    fn a_model_that_does_not_fit_is_refused_at_load() {
        let tokenizer = tokenizer_json();
        let model = model_bytes(DIMENSIONS);
        let missing = verified(&[(MODEL_FILE, &model)]).1;
        assert_eq!(
            E5EmbeddingProvider::new(&missing).unwrap_err(),
            AiError::MissingModelFile(TOKENIZER_FILE)
        );
        let missing = verified(&[(TOKENIZER_FILE, &tokenizer)]).1;
        assert_eq!(
            E5EmbeddingProvider::new(&missing).unwrap_err(),
            AiError::MissingModelFile(MODEL_FILE)
        );
        assert!(provider_with(b"not an onnx file", &tokenizer).is_err());
        assert!(provider_with(&model, b"{not a tokenizer").is_err());
        assert_eq!(
            provider_with(&model_bytes(8), &tokenizer).unwrap_err(),
            AiError::InvalidConfig("the model does not produce 384-dimensional vectors")
        );
    }

    /// Needs a `multilingual-e5-small` ONNX export (`model.onnx`, `tokenizer.json`):
    /// `FOLLOWGRID_TEST_E5_DIR=<dir> cargo test -p followgrid-ai -- --ignored real_model`.
    #[test]
    #[ignore = "needs model weights on disk"]
    fn real_model_puts_related_texts_closer_than_unrelated_ones() {
        let dir = std::env::var("FOLLOWGRID_TEST_E5_DIR").unwrap();
        let read = |name: &str| std::fs::read(std::path::Path::new(&dir).join(name)).unwrap();
        let (model, tokenizer) = (read(MODEL_FILE), read(TOKENIZER_FILE));
        let p = provider_with(&model, &tokenizer).unwrap();
        let dot = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>();
        let query = p.embed_query("quand sortons-nous la version ?").unwrap();
        let related = p
            .embed("On a décidé de livrer la nouvelle version vendredi.")
            .unwrap();
        let english = p.embed("We will ship the new release on Friday.").unwrap();
        let unrelated = p.embed("La cantine propose des pâtes à midi.").unwrap();
        assert!(dot(&query, &related) > dot(&query, &unrelated));
        assert!(dot(&query, &english) > dot(&query, &unrelated));
        println!(
            "related {:.3}, english {:.3}, unrelated {:.3}",
            dot(&query, &related),
            dot(&query, &english),
            dot(&query, &unrelated)
        );
    }
}
