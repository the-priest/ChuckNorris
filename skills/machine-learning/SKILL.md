---
name: machine-learning
description: Train and judge a model honestly, from a simple baseline to deep learning, and find out why one doesn't learn. Use for predictions, classification, scikit-learn, PyTorch or Kaggle.
license: MIT
metadata:
  title: Machine learning
  group: code
  credit: Chuck
  hint: train, evaluate, debug models
  when: train/fine tune/finetune/training + model/network/classifier/lora/predict, neural network/machine learning/deep learning/pytorch/tensorflow/scikit learn/sklearn/kaggle/xgboost, predict/predicts/prediction/forecast + model/prices/sales/data/customers/churn/house, classify + pictures/images/into/text/photos, model + doesnt learn/overfits/overfitting/accuracy, neural net/neural network/my model/the model/classifier/the network + learn/doesnt learn/loss/accuracy/overfit/converge/training/worse
---

# Machine learning

## The question first

What is decided with the result, and what does each kind of mistake cost? That gives the measure. **Accuracy lies when classes are uneven**: 99 % "no fraud" is right 99 % of the time and useless. Precision, recall, PR-AUC, or euros. For numbers: MAE in the unit people know.

Does it need learning at all? A rule, a mean, last year's value. **That is the baseline**, and it goes into the table first.

## Data

Look at it for an hour, by eye: twenty random rows, the extremes, gaps, duplicates, odd dates, wrong labels. Better labels beat better models.

**Split before anything else**, the way it will be used: by time when the future is predicted, by person, customer or house when several rows belong to one. Test data stays in a drawer until the very end.

**Leaks** are why something is too good: a column that is only known afterwards ("date of cancellation"), scaling or filling gaps computed over everything, the same person in train and test, near-duplicate pictures. 0.99 at first try? Look for the leak, don't celebrate. All preparation belongs into the `Pipeline`, fitted on the training part only.

## Build

1. Tables: `HistGradientBoosting`, LightGBM, CatBoost. Deep learning seldom wins there.
2. Pictures, text, sound: **take a trained model** and fit it on: embeddings + logistic regression first, then fine-tuning. Never from zero with a few thousand examples. For text ask whether a prompt does it: ```skill ai-app```.
3. Cross-validation, with its spread. One better run is chance. Tune last, with Optuna, with a limit.

## A net that doesn't learn

In this order:

1. **Can it learn one batch by heart?** Loss to nearly zero with 8 examples. If not, there's a mistake in the code, not in the settings.
2. Look at what really goes in, right before the model: pictures as pictures, tokens as text, labels to match, scaled?
3. Loss at the start: `ln(classes)`? Softmax twice (`CrossEntropyLoss` wants raw values)? `zero_grad`, `backward`, `step`, `train()`/`eval()` in the right places? Shapes that broadcast silently (`(N,1)` against `(N,)`)?
4. Learning rate: 3e-4 with AdamW; ten times up and down. NaN: smaller, clip gradients.
5. Train good, validation bad: more data, augmentation, stop early, smaller. Both bad: bigger, longer, better inputs.

Fix the seed, log everything (settings, git commit, data version), change one thing per run. Before a night-long run: ten minutes through *all* phases, saving and loading included. Memory out: smaller batch with accumulation, `bf16`.

## Judge

The test set **once**. A table: baseline, model, spread. Then the mistakes: look at the fifty worst; is there a pattern, a group it's bad for (age, region, language)? Is its probability true (calibration)?

Say what it can and can't, on which data, from when. If it decides about people (credit, jobs, health): a person decides, and there are laws (EU AI Act). In use: watch whether the inputs drift, and plan the retraining.
