use crate::{Color, Flood, Node, Offset, Primitive, Rect, TransferFunction};

impl<I> Node<I> {
    /// Normalizes the node, whose filter primitive subregion resolves to `subregion`.
    pub(crate) fn normalize(&mut self, subregion: Rect) {
        if self
            .primitive
            .input_count()
            .is_some_and(|count| count != self.inputs.len())
        {
            // Without inputs, the subregion would default to the filter region instead.
            self.subregion = subregion.into();
            self.inputs.clear();
            self.primitive = Primitive::Flood(Flood {
                color: Color::TRANSPARENT,
                opacity: 0.0,
            });

            return;
        }

        let disabled = match &mut self.primitive {
            Primitive::ComponentTransfer(transfer) => {
                for function in [
                    &mut transfer.red,
                    &mut transfer.green,
                    &mut transfer.blue,
                    &mut transfer.alpha,
                ] {
                    if let TransferFunction::Table(values) | TransferFunction::Discrete(values) =
                        function
                        && values.is_empty()
                    {
                        *function = TransferFunction::Identity;
                    }
                }

                false
            }
            Primitive::ConvolveMatrix(convolution) => {
                // An unsupported value invalidates its attribute ("Partial implementations"),
                // which then takes its initial value.
                if convolution.order_x == 0 || convolution.order_y == 0 {
                    (convolution.order_x, convolution.order_y) = (3, 3);
                }

                for (target, order) in [
                    (&mut convolution.target_x, convolution.order_x),
                    (&mut convolution.target_y, convolution.order_y),
                ] {
                    if target.is_some_and(|target| !u32::try_from(target).is_ok_and(|t| t < order))
                    {
                        *target = None;
                    }
                }

                if convolution
                    .divisor
                    .is_some_and(|divisor| divisor == 0.0 || !divisor.is_finite())
                {
                    convolution.divisor = None;
                }

                // A kernel matrix with the wrong number of entries disables the primitive (§9.9).
                let len =
                    u64::from(convolution.order_x).checked_mul(u64::from(convolution.order_y));
                Some(convolution.kernel.len() as u64) != len
            }
            Primitive::DropShadow(shadow) => {
                shadow.std_dev_x = shadow.std_dev_x.max(0.0);
                shadow.std_dev_y = shadow.std_dev_y.max(0.0);

                false
            }
            Primitive::GaussianBlur(blur) => {
                // A negative value disables the blur like zero does (§9.14), which browsers apply
                // per axis.
                blur.std_dev_x = blur.std_dev_x.max(0.0);
                blur.std_dev_y = blur.std_dev_y.max(0.0);

                false
            }
            // A radius that isn't positive disables the primitive (§9.17). This includes a zero
            // in only one of the two radii, which browsers instead treat as a window of one pixel
            // along that axis.
            Primitive::Morphology(morphology) => {
                !(morphology.radius_x > 0.0 && morphology.radius_y > 0.0)
            }
            Primitive::Turbulence(turbulence) => {
                // Negative values are unsupported (§9.21), and an unsupported value invalidates
                // the whole attribute ("Partial implementations"), which then takes its initial
                // value.
                if !(turbulence.base_frequency_x >= 0.0 && turbulence.base_frequency_y >= 0.0) {
                    turbulence.base_frequency_x = 0.0;
                    turbulence.base_frequency_y = 0.0;
                }

                if turbulence.num_octaves < 0 {
                    turbulence.num_octaves = 1;
                }

                false
            }
            _ => false,
        };

        // A disabled primitive passes its input on.
        if disabled {
            self.primitive = Primitive::Offset(Offset { dx: 0.0, dy: 0.0 });
        }
    }
}

impl<I> Primitive<I> {
    /// The number of inputs the primitive takes, or `None` for any number.
    fn input_count(&self) -> Option<usize> {
        match self {
            Self::Flood(_) | Self::Image(_) | Self::Turbulence(_) => Some(0),
            Self::Blend(_) | Self::Composite(_) | Self::DisplacementMap(_) => Some(2),
            Self::Merge(_) => None,
            Self::ColorMatrix(_)
            | Self::ComponentTransfer(_)
            | Self::ConvolveMatrix(_)
            | Self::DiffuseLighting(_)
            | Self::DropShadow(_)
            | Self::GaussianBlur(_)
            | Self::Morphology(_)
            | Self::Offset(_)
            | Self::SpecularLighting(_)
            | Self::Tile(_) => Some(1),
        }
    }
}

#[cfg(test)]
mod tests {
    use alloc::vec;

    use crate::{
        ComponentTransfer, ConvolveMatrix, Filter, GaussianBlur, Input, Morphology, Subregion,
        Turbulence,
    };

    use super::*;

    #[test]
    fn keeps_the_subregions_of_transparent_nodes() {
        let mut filter = Filter::<()>::new(Rect::new(0.0, 0.0, 100.0, 100.0));
        let mut flood = Node::new(Primitive::Flood(Flood::default()), []);
        flood.subregion = Rect::new(10.0, 10.0, 20.0, 20.0).into();
        let flood = filter.push(flood);
        let blur = Primitive::GaussianBlur(GaussianBlur::default());
        let invalid = filter.push(Node::new(blur, [flood, flood]));
        filter.push(Node::new(
            Primitive::Offset(Offset { dx: 1.0, dy: 1.0 }),
            [invalid],
        ));
        let subregions = filter.subregions();

        filter.normalize();

        assert_eq!(filter.subregions(), subregions);
        assert_eq!(filter.nodes()[1].inputs, []);
        assert_eq!(
            filter.nodes()[1].subregion,
            Subregion::from(Rect::new(10.0, 10.0, 20.0, 20.0))
        );
    }

    #[test]
    fn normalizing_twice_changes_nothing() {
        let mut filter = Filter::<()>::new(Rect::new(0.0, 0.0, 100.0, 100.0));
        let primitives = [
            Primitive::Morphology(Morphology::default()),
            Primitive::ConvolveMatrix(ConvolveMatrix {
                order_x: 0,
                target_x: Some(-1),
                divisor: Some(0.0),
                kernel: vec![1.0; 9],
                ..ConvolveMatrix::default()
            }),
            Primitive::GaussianBlur(GaussianBlur {
                std_dev_x: -1.0,
                std_dev_y: 2.0,
                ..GaussianBlur::default()
            }),
            Primitive::ComponentTransfer(ComponentTransfer {
                red: TransferFunction::Table(vec![]),
                ..ComponentTransfer::default()
            }),
        ];

        for primitive in primitives {
            filter.push(Node::new(primitive, [Input::SourceGraphic]));
        }

        filter.push(Node::new(
            Primitive::Turbulence(Turbulence {
                base_frequency_x: -0.1,
                num_octaves: -1,
                ..Turbulence::default()
            }),
            [],
        ));
        filter.normalize();
        let normalized = filter.clone();
        filter.normalize();

        assert_eq!(filter, normalized);
    }
}
